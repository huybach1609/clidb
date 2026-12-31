mod shell;
mod theme;
use clidb_core::Store;
use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    TaskExt as _, Window,
    assets::IconName,
    component::Icon,
    component::{ActiveTheme as _, label::Label},
};

const APP_ID: &str = "vn.io.weback1609.clidb";

struct Preview {
    summary: SharedString,
}

impl Preview {
    fn load() -> Self {
        let summary = match dirs::data_dir() {
            Some(dir) => match Store::new(dir.join(APP_ID)).snapshot() {
                Ok(commands) => format!("{} lệnh đã lưu", commands.len()),
                Err(_) => "Không đọc được data.json".into(),
            },
            None => "Không tìm thấy thư mục dữ liệu".into(),
        };
        Self {
            summary: summary.into(),
        }
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        shell::frame(cx).child(shell::toolbar(cx)).child(
            shell::content()
                .items_center()
                .justify_center()
                .gap_2()
                .p_4()
                .child(
                    Icon::new(IconName::Terminal)
                        .size_8()
                        .text_color(cx.theme().primary),
                )
                .child(theme::code(cx).child(self.summary.clone()))
                .child(
                    Label::new("Bản xem trước GPUI · Chỉ đọc")
                        .text_color(cx.theme().muted_foreground),
                ),
        )
    }
}

fn main() {
    let preview = Preview::load();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            gpui_kit::open_window(shell::options(cx), cx, move |window, cx| {
                window.set_window_title("CLIDB · GPUI");
                cx.new(|_| preview)
            })
            .detach_and_log_err(cx);
        });
}
