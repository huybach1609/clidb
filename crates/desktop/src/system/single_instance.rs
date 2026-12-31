#[cfg(target_os = "linux")]
use std::{
    fs,
    io::{self, ErrorKind, Read as _, Write as _},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use gpui_kit::{App, AppContext as _, Global};

#[cfg(target_os = "linux")]
const ACTIVATE_MSG: &[u8] = b"activate\n";
#[cfg(target_os = "linux")]
const ACK_MSG: &[u8] = b"ok\n";
#[cfg(target_os = "linux")]
const IO_TIMEOUT: Duration = Duration::from_millis(500);
#[cfg(target_os = "linux")]
const ACCEPT_TIMEOUT: Duration = Duration::from_millis(200);

pub enum AcquireOutcome {
    Primary(SingleInstance),
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Secondary,
}

#[cfg(target_os = "linux")]
pub struct SingleInstance {
    path: PathBuf,
    listener: Option<UnixListener>,
    shutdown: Arc<AtomicBool>,
    owns_socket: bool,
}

#[cfg(not(target_os = "linux"))]
pub struct SingleInstance;

#[cfg(target_os = "linux")]
#[derive(Clone)]
struct ReleaseHandle {
    path: PathBuf,
    shutdown: Arc<AtomicBool>,
    owns_socket: bool,
}

#[cfg(target_os = "linux")]
impl ReleaseHandle {
    fn release(&self) {
        if !self.owns_socket {
            return;
        }
        if self.shutdown.swap(true, Ordering::SeqCst) {
            return;
        }
        if self.path.exists() {
            let _ = UnixStream::connect(&self.path);
        }
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(target_os = "linux")]
impl SingleInstance {
    fn new(path: PathBuf, listener: UnixListener) -> Self {
        Self {
            path,
            listener: Some(listener),
            shutdown: Arc::new(AtomicBool::new(false)),
            owns_socket: true,
        }
    }

    fn degraded(path: PathBuf) -> Self {
        Self {
            path,
            listener: None,
            shutdown: Arc::new(AtomicBool::new(true)),
            owns_socket: false,
        }
    }

    fn release_handle(&self) -> ReleaseHandle {
        ReleaseHandle {
            path: self.path.clone(),
            shutdown: Arc::clone(&self.shutdown),
            owns_socket: self.owns_socket,
        }
    }

    fn start_listener(&mut self) -> Option<mpsc::Receiver<()>> {
        let listener = self.listener.take()?;
        let shutdown = Arc::clone(&self.shutdown);
        let (tx, rx) = mpsc::sync_channel(8);

        let spawned = thread::Builder::new()
            .name("clidb-single-instance".into())
            .spawn(move || {
                for incoming in listener.incoming() {
                    if shutdown.load(Ordering::SeqCst) {
                        break;
                    }
                    match incoming {
                        Ok(mut stream) => {
                            let _ = stream.set_read_timeout(Some(ACCEPT_TIMEOUT));
                            let _ = stream.set_write_timeout(Some(ACCEPT_TIMEOUT));
                            let mut buf = [0u8; 64];
                            if let Ok(n) = stream.read(&mut buf)
                                && buf[..n].starts_with(b"activate")
                            {
                                let _ = stream.write_all(ACK_MSG);
                                let _ = tx.try_send(());
                            }
                        }
                        Err(err) if err.kind() == ErrorKind::Interrupted => continue,
                        Err(_) => {
                            if shutdown.load(Ordering::SeqCst) {
                                break;
                            }
                            break;
                        }
                    }
                }
            });

        match spawned {
            Ok(_) => Some(rx),
            Err(err) => {
                eprintln!("clidb: failed to start single-instance listener: {err}");
                None
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Drop for SingleInstance {
    fn drop(&mut self) {
        self.release_handle().release();
    }
}

#[cfg(target_os = "linux")]
fn default_socket_path() -> PathBuf {
    dirs::runtime_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("{}.sock", crate::APP_ID))
}

#[cfg(target_os = "linux")]
fn notify_existing(path: &Path) -> io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    stream.write_all(ACTIVATE_MSG)?;
    stream.flush()?;
    let mut ack = [0u8; 16];
    let _ = stream.read(&mut ack);
    Ok(())
}

#[cfg(target_os = "linux")]
fn acquire_at(path: PathBuf) -> io::Result<AcquireOutcome> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match UnixListener::bind(&path) {
        Ok(listener) => Ok(AcquireOutcome::Primary(SingleInstance::new(path, listener))),
        Err(err) if err.kind() == ErrorKind::AddrInUse => match notify_existing(&path) {
            Ok(()) => Ok(AcquireOutcome::Secondary),
            Err(connect_err)
                if matches!(
                    connect_err.kind(),
                    ErrorKind::ConnectionRefused | ErrorKind::NotFound
                ) =>
            {
                let _ = fs::remove_file(&path);
                match UnixListener::bind(&path) {
                    Ok(listener) => {
                        Ok(AcquireOutcome::Primary(SingleInstance::new(path, listener)))
                    }
                    Err(retry_err) if retry_err.kind() == ErrorKind::AddrInUse => {
                        notify_existing(&path)?;
                        Ok(AcquireOutcome::Secondary)
                    }
                    Err(retry_err) => Err(retry_err),
                }
            }
            Err(connect_err) => Err(connect_err),
        },
        Err(err) => Err(err),
    }
}

pub fn acquire() -> AcquireOutcome {
    #[cfg(target_os = "linux")]
    {
        let path = default_socket_path();
        match acquire_at(path.clone()) {
            Ok(outcome) => outcome,
            Err(err) => {
                eprintln!(
                    "clidb: single-instance unavailable ({}): {err}",
                    path.display()
                );
                AcquireOutcome::Primary(SingleInstance::degraded(path))
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        AcquireOutcome::Primary(SingleInstance)
    }
}

struct InstanceGlobal(#[allow(dead_code)] SingleInstance);

impl Global for InstanceGlobal {}

#[cfg(target_os = "linux")]
fn activate_existing_window(cx: &mut App) {
    cx.activate(true);
    if let Some(handle) = cx
        .active_window()
        .or_else(|| cx.windows().into_iter().next())
    {
        let _ = handle.update(cx, |_, window, _| {
            window.activate_window();
        });
    }
}

pub(super) fn attach(
    #[cfg_attr(not(target_os = "linux"), allow(unused_mut))] mut instance: SingleInstance,
    cx: &mut App,
) {
    #[cfg(target_os = "linux")]
    {
        let restart_release = instance.release_handle();
        let quit_release = instance.release_handle();
        cx.on_app_restart(move |_| restart_release.release())
            .detach();
        cx.on_app_quit(move |_| {
            quit_release.release();
            async {}
        })
        .detach();

        if let Some(rx) = instance.start_listener() {
            cx.spawn(async move |cx| {
                let mut rx = rx;
                while let Some(next_rx) = cx
                    .background_spawn(async move { rx.recv().ok().map(|()| rx) })
                    .await
                {
                    rx = next_rx;
                    cx.update(activate_existing_window);
                }
            })
            .detach();
        }
    }
    cx.set_global(InstanceGlobal(instance));
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_socket_dir() -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("clidb-single-inst-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn primary_then_secondary_notifies_primary_and_releases_on_drop() {
        let dir = temp_socket_dir();
        let sock = dir.join("app.sock");

        let mut primary = match acquire_at(sock.clone()).unwrap() {
            AcquireOutcome::Primary(instance) => instance,
            AcquireOutcome::Secondary => panic!("first instance should be primary"),
        };
        let rx = primary.start_listener().expect("listener should start");

        assert!(matches!(
            acquire_at(sock.clone()).unwrap(),
            AcquireOutcome::Secondary
        ));
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(()));

        drop(primary);
        assert!(!sock.exists(), "socket should be removed on drop");

        let relaunched = acquire_at(sock.clone()).unwrap();
        assert!(matches!(relaunched, AcquireOutcome::Primary(_)));
        drop(relaunched);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_socket_file_is_recovered_by_new_primary() {
        let dir = temp_socket_dir();
        let sock = dir.join("stale.sock");

        {
            let _listener = UnixListener::bind(&sock).unwrap();
        }
        assert!(sock.exists(), "dropped raw listener leaves stale socket");

        // Parallel tests fork shells that briefly inherit the listener until exec.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while UnixStream::connect(&sock).is_ok() && std::time::Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        let outcome = acquire_at(sock.clone()).unwrap();
        assert!(matches!(outcome, AcquireOutcome::Primary(_)));
        drop(outcome);

        let _ = fs::remove_dir_all(&dir);
    }
}
