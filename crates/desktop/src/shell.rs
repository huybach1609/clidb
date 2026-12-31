use crate::theme;
use clidb_gpui::i18n::Msg;
use gpui_kit::{
    App, Bounds, Div, FontWeight, ParentElement as _, Styled as _, Window, WindowBounds,
    WindowDecorations, WindowOptions,
    assets::IconName,
    component::{ActiveTheme as _, Icon, TitleBar, h_flex},
    div, px, size,
};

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

pub fn frame(window: &Window, cx: &App) -> Div {
    theme::surface(cx).overflow_hidden().child(
        TitleBar::new()
            .child(
                h_flex()
                    .h_full()
                    .min_w_0()
                    .gap_2()
                    .pl_3()
                    .pr_2()
                    .child(
                        Icon::new(IconName::SquareTerminal)
                            .size_4()
                            .flex_shrink_0()
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("CLIDB"),
                    )
                    .children(crate::system::menu_bar(window, cx)),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .px_2()
                    .child(crate::preferences::language())
                    .child(theme::switch(cx))
                    .child(crate::preferences::about()),
            ),
    )
}

pub fn toolbar(cx: &App) -> Div {
    h_flex()
        .flex_shrink_0()
        .justify_between()
        .gap_3()
        .px_5()
        .py_4()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(Msg::SavedCommands.text()),
        )
}

pub fn content() -> Div {
    div().flex().flex_col().flex_1().min_h_0().overflow_hidden()
}
