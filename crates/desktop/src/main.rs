mod commands;
mod preferences;
mod shell;
mod system;
mod theme;

use commands::CommandPage;
use gpui_kit::{AppContext as _, TaskExt as _};

const APP_ID: &str = "vn.io.weback1609.clidb";

fn main() {
    let system::AcquireOutcome::Primary(instance) = system::acquire_instance() else {
        return;
    };
    let page = CommandPage::load();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            preferences::restore(cx);
            system::init(instance, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            gpui_kit::open_window(shell::options(cx), cx, move |window, cx| {
                window.set_window_title("CLIDB · GPUI");
                cx.new(|_| page)
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
pub(crate) mod test_locale {
    use gpui_kit::component::{locale, set_locale};
    use std::sync::Mutex;

    static LOCK: Mutex<()> = Mutex::new(());

    struct Restore(String);

    impl Drop for Restore {
        fn drop(&mut self) {
            set_locale(&self.0);
        }
    }

    pub(crate) fn with_lock<R>(f: impl FnOnce() -> R) -> R {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _restore = Restore(locale().to_string());
        f()
    }
}
