mod menu;
mod single_instance;

use gpui_kit::{App, Div, Window};

pub use single_instance::{AcquireOutcome, SingleInstance, acquire as acquire_instance};

pub fn init(instance: SingleInstance, cx: &mut App) {
    single_instance::attach(instance, cx);
    menu::init(cx);
}

pub fn sync_menus(cx: &mut App) {
    menu::sync(cx);
}

pub fn menu_bar(window: &Window, cx: &App) -> Option<Div> {
    menu::bar(window, cx)
}
