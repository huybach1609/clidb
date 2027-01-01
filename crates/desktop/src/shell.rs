use crate::theme;
use gpui_kit::{
    App, Bounds, Div, Entity, ParentElement as _, Styled as _, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions,
    component::{ActiveTheme as _, h_flex, menu::AppMenuBar},
    div, px, size,
};

pub fn options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(800.), px(600.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(420.), px(300.))),
        app_id: Some(super::APP_ID.into()),
        window_background: WindowBackgroundAppearance::Opaque,
        window_decorations: Some(WindowDecorations::Server),
        titlebar: Some(TitlebarOptions {
            title: Some("CLIDB".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        ..WindowOptions::default()
    }
}

pub fn frame(menu_bar: Option<Entity<AppMenuBar>>, cx: &App) -> Div {
    let theme = cx.theme();
    theme::surface(cx)
        .overflow_hidden()
        .children(menu_bar.map(|bar| {
            h_flex()
                .h(px(30.))
                .flex_shrink_0()
                .px_2()
                .items_center()
                .text_size(px(13.))
                .bg(theme.title_bar)
                .border_b_1()
                .border_color(theme.border)
                .child(bar)
        }))
}

pub fn content() -> Div {
    div().flex().flex_col().flex_1().min_h_0().overflow_hidden()
}
