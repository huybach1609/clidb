use gpui_kit::{
    App, Div, SharedString, Styled as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _, Theme, ThemeMode,
        button::{Button, ButtonVariants as _},
    },
    div, rgb,
};

pub fn init(cx: &mut App) {
    Theme::sync_system_appearance(None, cx);
    apply_palette(cx);
}

fn apply_palette(cx: &mut App) {
    Theme::update(cx, |theme| {
        let (brand, hover, pressed, ink) = if theme.is_dark() {
            (0x62dbc3, 0x85e6d2, 0x4ec4ad, 0x092f2b)
        } else {
            (0x087568, 0x086357, 0x064c45, 0xffffff)
        };
        theme.colors.primary = rgb(brand).into();
        theme.colors.primary_hover = rgb(hover).into();
        theme.colors.primary_active = rgb(pressed).into();
        theme.colors.primary_foreground = rgb(ink).into();
        theme.colors.ring = theme.colors.primary;
    });
}

pub fn surface(cx: &App) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .font_family(cx.theme().font_family.clone())
        .text_sm()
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

pub fn switch(cx: &App) -> Button {
    let (icon, label, next) = if cx.theme().is_dark() {
        (
            IconName::Sun,
            "Chuyển sang giao diện sáng",
            ThemeMode::Light,
        )
    } else {
        (IconName::Moon, "Chuyển sang giao diện tối", ThemeMode::Dark)
    };
    icon_button("theme", icon, label).on_click(move |_, window: &mut Window, cx| {
        Theme::change(next, Some(window), cx);
        apply_palette(cx);
    })
}
