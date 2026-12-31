use crate::{CliCommand, CommandError};
use serde::Serialize;
use std::{
    io::{BufRead, BufReader, Read},
    process::{Command, Stdio},
    thread,
};

#[derive(Debug, Clone, Serialize)]
pub struct CommandLog {
    pub id: String,
    pub text: String,
    pub stream: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommandFinished {
    pub id: String,
    pub success: bool,
    pub exit_code: Option<i32>,
}

#[derive(Debug)]
pub enum CommandEvent {
    Log(CommandLog),
    Finished(CommandFinished),
}

fn process_for(command: &CliCommand) -> Command {
    let text = command.command.trim();
    let text = text.strip_prefix("sudo ").unwrap_or(text);
    let mut process = if cfg!(target_os = "windows") {
        if command.requires_root {
            let mut p = Command::new("powershell");
            p.args([
                "-Command",
                "Start-Process",
                "cmd",
                "-ArgumentList",
                &format!("'/c {}'", text.replace('\'', "''")),
                "-Verb",
                "RunAs",
                "-Wait",
            ]);
            p
        } else {
            let mut p = Command::new("cmd");
            p.args(["/C", text]);
            p
        }
    } else if cfg!(target_os = "macos") && command.requires_root {
        let mut p = Command::new("osascript");
        p.args([
            "-e",
            "on run argv",
            "-e",
            "do shell script (item 1 of argv) with administrator privileges",
            "-e",
            "end run",
            "--",
            text,
        ]);
        p
    } else if command.requires_root {
        // pkexec clears the environment. Pass assignments as separate arguments.
        let mut p = Command::new("pkexec");
        p.args(["env", "--"]);
        for (key, value) in &command.envs {
            p.arg(format!("{key}={value}"));
        }
        p.args(["sh", "-c", text]);
        return p;
    } else {
        let mut p = Command::new("sh");
        p.args(["-c", text]);
        p
    };
    process.envs(&command.envs);
    process
}

/// Startup failures return synchronously. Once started, both streams drain
/// concurrently before a single Finished event is sent on the worker thread.
pub fn execute(
    command: &CliCommand,
    emit: impl Fn(CommandEvent) + Send + Sync + 'static,
) -> Result<(), CommandError> {
    command.validate_envs()?;
    start(process_for(command), command.id.clone(), emit)
}

fn start(
    mut process: Command,
    id: String,
    emit: impl Fn(CommandEvent) + Send + Sync + 'static,
) -> Result<(), CommandError> {
    let mut child = process
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| CommandError::with_detail("errors.saveCli.executeCommand", e))?;
    thread::spawn(move || {
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        thread::scope(|scope| {
            if let Some(out) = stdout {
                scope.spawn(|| drain(out, "stdout", &id, &emit));
            }
            if let Some(err) = stderr {
                drain(err, "stderr", &id, &emit);
            }
        });
        let status = child.wait().ok();
        emit(CommandEvent::Finished(CommandFinished {
            id,
            success: status.is_some_and(|s| s.success()),
            exit_code: status.and_then(|s| s.code()),
        }));
    });
    Ok(())
}

fn drain(reader: impl Read, stream: &'static str, id: &str, emit: &impl Fn(CommandEvent)) {
    for line in BufReader::new(reader).split(b'\n').map_while(Result::ok) {
        let line = line.strip_suffix(b"\r").unwrap_or(&line);
        emit(CommandEvent::Log(CommandLog {
            id: id.to_owned(),
            text: String::from_utf8_lossy(line).into_owned(),
            stream,
        }));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt, sync::mpsc, time::Duration};

    fn command(id: &str, script: &str) -> CliCommand {
        CliCommand {
            id: id.into(),
            name: id.into(),
            command: script.into(),
            requires_root: false,
            envs: [("VALUE".into(), format!("hello {id}"))].into(),
        }
    }

    fn collect(rx: mpsc::Receiver<CommandEvent>) -> Vec<CommandEvent> {
        let mut events = Vec::new();
        loop {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(event) => events.push(event),
                Err(mpsc::RecvTimeoutError::Disconnected) => return events,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("executor stalled"),
            }
        }
    }

    #[test]
    fn streams_are_isolated_and_finish_once_after_both_pipes_close() {
        let (tx, rx) = mpsc::channel();
        for id in ["a", "b"] {
            let tx = tx.clone();
            let cmd = command(id, r#"printf '%s\n' "$VALUE"; printf 'error' >&2; exit 7"#);
            execute(&cmd, move |e| tx.send(e).unwrap()).unwrap();
        }
        drop(tx);
        let events = collect(rx);
        for id in ["a", "b"] {
            let mut lines = Vec::new();
            let mut finished = false;
            for event in &events {
                match event {
                    CommandEvent::Log(log) if log.id == id => {
                        assert!(!finished);
                        lines.push((log.stream, log.text.clone()));
                    }
                    CommandEvent::Finished(result) if result.id == id => {
                        assert!(!finished);
                        assert_eq!(
                            serde_json::to_value(result).unwrap(),
                            serde_json::json!({"id":id,"success":false,"exit_code":7})
                        );
                        finished = true;
                    }
                    _ => {}
                }
            }
            assert!(finished);
            lines.sort();
            assert_eq!(
                lines,
                [
                    ("stderr", "error".into()),
                    ("stdout", format!("hello {id}"))
                ]
            );
        }
    }

    #[test]
    fn handles_large_output_and_invalid_utf8() {
        let (tx, rx) = mpsc::channel();
        let cmd = command(
            "bulk",
            r#"printf '\377\n'; yes abc | head -n 30000; echo end >&2"#,
        );
        execute(&cmd, move |e| tx.send(e).unwrap()).unwrap();
        let events = collect(rx);
        assert_eq!(events.len(), 30003);
        assert!(matches!(events.last(),Some(CommandEvent::Finished(f)) if f.success));
        assert!(events
            .iter()
            .any(|e| matches!(e,CommandEvent::Log(l) if l.text=="�")));
    }

    #[test]
    fn spawn_error_is_returned_without_events() {
        let dir = tempfile::tempdir().unwrap();
        let missing = Command::new(dir.path().join("missing"));
        assert_eq!(
            start(missing, "a".into(), |_| panic!("unexpected event"))
                .unwrap_err()
                .message_key,
            "errors.saveCli.executeCommand"
        );
    }

    #[test]
    fn pkexec_denial_never_falls_back_to_the_shell() {
        let dir = tempfile::tempdir().unwrap();
        let mock = dir.path().join("pkexec");
        fs::write(&mock, "#!/bin/sh\nexit 126\n").unwrap();
        fs::set_permissions(&mock, fs::Permissions::from_mode(0o700)).unwrap();
        let mut cmd = command("admin", "sudo echo unexpected");
        cmd.requires_root = true;
        let mut process = process_for(&cmd);
        assert_eq!(process.get_program(), "pkexec");
        assert_eq!(
            process.get_args().collect::<Vec<_>>(),
            [
                "env",
                "--",
                "VALUE=hello admin",
                "sh",
                "-c",
                "echo unexpected"
            ]
        );
        process.env("PATH", dir.path());
        let (tx, rx) = mpsc::channel();
        start(process, cmd.id, move |e| tx.send(e).unwrap()).unwrap();
        assert!(
            matches!(&collect(rx)[..], [CommandEvent::Finished(f)] if !f.success && f.exit_code == Some(126))
        );
    }
}
