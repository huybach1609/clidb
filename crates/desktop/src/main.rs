mod commands;
mod preferences;
mod shell;
mod theme;

use commands::CommandPage;
use gpui_kit::{AppContext as _, TaskExt as _};

const APP_ID: &str = "vn.io.weback1609.clidb";

fn main() {
    let page = CommandPage::load();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            preferences::restore(cx);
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
