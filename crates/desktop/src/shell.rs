use crate::theme;
use clidb_gpui::i18n::Msg;
use gpui_kit::{
    App, Bounds, Div, FontWeight, Image, ImageFormat, IntoElement, ParentElement as _, Styled as _,
    WindowBounds, WindowDecorations, WindowOptions,
    component::{ActiveTheme as _, TitleBar, h_flex},
    div, img, px, size,
};
use std::sync::{Arc, LazyLock};

pub fn options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(800.), px(600.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(420.), px(300.))),
        app_id: Some(super::APP_ID.into()),
        window_background: gpui_kit::WindowBackgroundAppearance::Transparent,
        window_decorations: Some(WindowDecorations::Client),
        ..TitleBar::window_options()
    }
}

/// The logo shared with the Tauri build.
fn logo() -> Arc<Image> {
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
        Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../assets/app-icon.png").to_vec(),
        ))
    });
    LOGO.clone()
}

pub fn frame(count: Option<usize>, actions: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    theme::surface(cx).overflow_hidden().child(
        TitleBar::new()
            .child(
                h_flex()
                    .h_full()
                    .min_w_0()
                    .gap_2()
                    .pl_3()
                    .child(img(logo()).size(px(18.)).flex_shrink_0())
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .child(Msg::SavedCommands.text()),
                    )
                    .children(count.map(|count| {
                        div()
                            .flex_shrink_0()
                            .px_2()
                            .rounded_full()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.muted)
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(count.to_string())
                    })),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .pr_2()
                    .children(crate::system::menu_button(cx))
                    .child(crate::preferences::language())
                    .child(theme::switch(cx))
                    .child(actions)
                    .child(div().ml_1().h_4().w(px(1.)).bg(theme.border)),
            ),
    )
}

pub fn content() -> Div {
    div().flex().flex_col().flex_1().min_h_0().overflow_hidden()
}
