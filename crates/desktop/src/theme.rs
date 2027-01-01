use gpui_kit::{
    App, Div, Hsla, SharedString, Styled as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _, Theme, ThemeMode,
        button::{Button, ButtonVariants as _},
    },
    div, px, rgb,
};

pub fn init(mode: Option<ThemeMode>, cx: &mut App) {
    let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
        include_bytes!("../assets/fonts/Inter-400.ttf").into(),
        include_bytes!("../assets/fonts/Inter-500.ttf").into(),
        include_bytes!("../assets/fonts/Inter-600.ttf").into(),
        include_bytes!("../assets/fonts/Inter-700.ttf").into(),
        include_bytes!("../assets/fonts/JetBrainsMono-400.ttf").into(),
        include_bytes!("../assets/fonts/JetBrainsMono-600.ttf").into(),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("clidb: could not load bundled fonts: {err}");
    }
    if let Some(mode) = mode {
        Theme::change(mode, None, cx);
    } else {
        Theme::sync_system_appearance(None, cx);
    }
    apply_theme(cx);
}

/// Theme changes reset the families and colors, so reapply them after every change.
fn apply_theme(cx: &mut App) {
    Theme::update(cx, |theme| {
        theme.font_family = "Inter".into();
        theme.mono_font_family = "JetBrains Mono".into();
        theme.font_size = px(13.5);
        theme.mono_font_size = px(12.5);
        if theme.is_dark() {
            theme.colors.primary = rgb(0x3b82f6).into();
            theme.colors.primary_hover = rgb(0x60a5fa).into();
            theme.colors.primary_active = rgb(0x2563eb).into();
            theme.colors.primary_foreground = rgb(0xffffff).into();
            theme.colors.button_primary = rgb(0x3b82f6).into();
            theme.colors.button_primary_hover = rgb(0x60a5fa).into();
            theme.colors.button_primary_active = rgb(0x2563eb).into();
            theme.colors.button_primary_foreground = rgb(0xffffff).into();
            theme.colors.ring = rgb(0x60a5fa).into();
            theme.colors.background = rgb(0x14161a).into();
            theme.colors.title_bar = rgb(0x1a1d23).into();
            theme.colors.secondary = rgb(0x1a1d23).into();
            theme.colors.list = rgb(0x1b1e24).into();
            theme.colors.group_box = rgb(0x1b1e24).into();
            theme.colors.list_hover = rgb(0x232730).into();
            theme.colors.list_active = rgb(0x1e293b).into();
            theme.colors.list_active_border = rgb(0x3b82f6).into();
            theme.colors.border = rgb(0x2a2f3a).into();
            theme.colors.muted = rgb(0x20242c).into();
            theme.colors.muted_foreground = rgb(0x94a3b8).into();
        } else {
            theme.colors.primary = rgb(0x2563eb).into();
            theme.colors.primary_hover = rgb(0x1d4ed8).into();
            theme.colors.primary_active = rgb(0x1e40af).into();
            theme.colors.primary_foreground = rgb(0xffffff).into();
            theme.colors.button_primary = rgb(0x2563eb).into();
            theme.colors.button_primary_hover = rgb(0x1d4ed8).into();
            theme.colors.button_primary_active = rgb(0x1e40af).into();
            theme.colors.button_primary_foreground = rgb(0xffffff).into();
            theme.colors.ring = rgb(0x3b82f6).into();
            theme.colors.background = rgb(0xf7f8fa).into();
            theme.colors.title_bar = rgb(0xf0f2f5).into();
            theme.colors.secondary = rgb(0xf0f2f5).into();
            theme.colors.list = rgb(0xffffff).into();
            theme.colors.group_box = rgb(0xffffff).into();
            theme.colors.list_hover = rgb(0xf3f5f8).into();
            theme.colors.list_active = rgb(0xeff6ff).into();
            theme.colors.list_active_border = rgb(0x93c5fd).into();
            theme.colors.border = rgb(0xe4e7ec).into();
            theme.colors.muted = rgb(0xf1f3f6).into();
            theme.colors.muted_foreground = rgb(0x64748b).into();
        }
    });
}

pub fn output_surface(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        rgb(0x111318).into()
    } else {
        rgb(0x181b22).into()
    }
}

pub fn output_foreground() -> Hsla {
    rgb(0xe2e8f0).into()
}

pub fn output_stderr() -> Hsla {
    rgb(0xfb7185).into()
}

pub fn output_muted() -> Hsla {
    rgb(0x94a3b8).into()
}

pub fn surface(cx: &App) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .font_family(cx.theme().font_family.clone())
        .text_size(cx.theme().font_size)
        .bg(cx.theme().background)
        .text_color(cx.theme().foreground)
}

pub fn code(cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(cx.theme().mono_font_size)
}

pub fn icon_button(
    id: impl Into<gpui_kit::ElementId>,
    icon: IconName,
    label: impl Into<SharedString>,
) -> Button {
    let label = label.into();
    Button::new(id)
        .small()
        .ghost()
        .icon(Icon::new(icon))
        .accessibility_label(label.clone())
        .tooltip(label)
}

pub fn toggle(window: &mut Window, cx: &mut App) {
    let next = if cx.theme().is_dark() {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };
    Theme::change(next, Some(window), cx);
    apply_theme(cx);
    crate::system::sync_menus(cx);
    crate::preferences::save(
        "theme",
        if cx.theme().is_dark() {
            "dark"
        } else {
            "light"
        },
        window,
        cx,
    );
}
