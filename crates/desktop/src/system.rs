mod menu;
mod single_instance;

use gpui_kit::{App, Entity, component::menu::AppMenuBar};

pub use menu::{CreateCommand, ReloadCommands};
pub use single_instance::{AcquireOutcome, SingleInstance, acquire as acquire_instance};

pub fn init(instance: SingleInstance, cx: &mut App) {
    single_instance::attach(instance, cx);
    menu::init(cx);
}

pub fn sync_menus(cx: &mut App) {
    menu::sync(cx);
}

pub fn menu_bar(cx: &mut App) -> Option<Entity<AppMenuBar>> {
    menu::menu_bar(cx)
}
