mod menu;
mod single_instance;

use gpui_kit::{App, IntoElement};

pub use single_instance::{AcquireOutcome, SingleInstance, acquire as acquire_instance};

pub fn init(instance: SingleInstance, cx: &mut App) {
    single_instance::attach(instance, cx);
    menu::init(cx);
}

pub fn sync_menus(cx: &mut App) {
    menu::sync(cx);
}

pub fn menu_button(cx: &App) -> Option<impl IntoElement> {
    menu::button(cx)
}
