use clidb_gpui::i18n::Msg;
use gpui_kit::{
    App, Entity, Global, KeyBinding, Menu, MenuItem, OsAction, OwnedMenu, WeakEntity, Window,
    actions,
    base::GlobalState,
    component::{
        ActiveTheme as _,
        input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
        menu::{AppMenuBar, set_window_menu},
    },
};

actions!(
    clidb,
    [
        CreateCommand,
        ReloadCommands,
        UseVietnamese,
        UseEnglish,
        OpenAbout,
        ToggleDarkMode,
        ToggleFullscreen,
        MinimizeWindow,
        ZoomWindow,
        CloseWindow,
        Restart,
        Quit,
    ]
);

#[derive(Default)]
struct MenuBarSlot(Option<WeakEntity<AppMenuBar>>);

impl Global for MenuBarSlot {}

fn with_active_window(cx: &mut App, f: impl FnOnce(&mut Window, &mut App)) {
    let Some(handle) = cx
        .active_window()
        .or_else(|| cx.windows().into_iter().next())
    else {
        return;
    };
    let _ = handle.update(cx, |_, window, cx| {
        f(window, cx);
    });
}

fn bind_shortcuts(cx: &mut App) {
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-n", CreateCommand, None),
        KeyBinding::new("cmd-r", ReloadCommands, None),
        KeyBinding::new("cmd-shift-d", ToggleDarkMode, None),
        KeyBinding::new("ctrl-cmd-f", ToggleFullscreen, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-q", Quit, None),
    ]);

    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-n", CreateCommand, None),
        KeyBinding::new("ctrl-r", ReloadCommands, None),
        KeyBinding::new("ctrl-shift-d", ToggleDarkMode, None),
        KeyBinding::new("f11", ToggleFullscreen, None),
        KeyBinding::new("ctrl-w", CloseWindow, None),
        KeyBinding::new("ctrl-q", Quit, None),
    ]);
}

pub(super) fn init(cx: &mut App) {
    // Bind keys before building menus so `cx.set_menus` captures the shortcuts.
    bind_shortcuts(cx);

    // Defer window mutations out of `on_action` so AppMenuBar/PopupMenu dispatch
    // never re-enters an already-borrowed window handle.
    cx.on_action(|_: &UseVietnamese, cx| {
        cx.defer(|cx| {
            with_active_window(cx, |window, cx| {
                crate::preferences::set_language("vi", window, cx)
            })
        });
    });
    cx.on_action(|_: &UseEnglish, cx| {
        cx.defer(|cx| {
            with_active_window(cx, |window, cx| {
                crate::preferences::set_language("en", window, cx)
            })
        });
    });
    cx.on_action(|_: &OpenAbout, cx| {
        cx.defer(|cx| with_active_window(cx, crate::preferences::open_about));
    });
    cx.on_action(|_: &ToggleDarkMode, cx| {
        cx.defer(|cx| with_active_window(cx, crate::theme::toggle));
    });
    cx.on_action(|_: &ToggleFullscreen, cx| {
        cx.defer(|cx| with_active_window(cx, |window, _| window.toggle_fullscreen()));
    });
    cx.on_action(|_: &MinimizeWindow, cx| {
        cx.defer(|cx| with_active_window(cx, |window, _| window.minimize_window()));
    });
    cx.on_action(|_: &ZoomWindow, cx| {
        cx.defer(|cx| with_active_window(cx, |window, _| window.zoom_window()));
    });
    cx.on_action(|_: &CloseWindow, cx| {
        cx.defer(|cx| with_active_window(cx, |window, _| window.remove_window()));
    });
    cx.on_action(|_: &Restart, cx| {
        cx.restart();
    });
    cx.on_action(|_: &Quit, cx| {
        cx.quit();
    });

    sync(cx);
}

pub fn build_menus(dark: bool) -> Vec<Menu> {
    let about_label = format!("{} CLIDB…", Msg::About.text());

    #[cfg(target_os = "macos")]
    let app_menu = Menu::new("CLIDB").items([
        MenuItem::action(about_label.clone(), OpenAbout),
        MenuItem::separator(),
        MenuItem::os_submenu("Services", gpui_kit::SystemMenuType::Services),
        MenuItem::separator(),
        MenuItem::action(Msg::MenuRestart.text(), Restart),
        MenuItem::action(Msg::MenuQuit.text(), Quit),
    ]);

    #[cfg(target_os = "macos")]
    let file_menu = Menu::new(Msg::MenuFile.text()).items([
        MenuItem::action(Msg::Add.text(), CreateCommand),
        MenuItem::action(Msg::Reload.text(), ReloadCommands),
        MenuItem::separator(),
        MenuItem::action(Msg::MenuCloseWindow.text(), CloseWindow),
    ]);

    #[cfg(not(target_os = "macos"))]
    let file_menu = Menu::new(Msg::MenuFile.text()).items([
        MenuItem::action(Msg::Add.text(), CreateCommand),
        MenuItem::action(Msg::Reload.text(), ReloadCommands),
        MenuItem::separator(),
        MenuItem::action(Msg::MenuCloseWindow.text(), CloseWindow),
        MenuItem::action(Msg::MenuRestart.text(), Restart),
        MenuItem::separator(),
        MenuItem::action(Msg::MenuQuit.text(), Quit),
    ]);

    let edit_menu = Menu::new(Msg::MenuEdit.text()).items([
        MenuItem::os_action(Msg::MenuUndo.text(), Undo, OsAction::Undo),
        MenuItem::os_action(Msg::MenuRedo.text(), Redo, OsAction::Redo),
        MenuItem::separator(),
        MenuItem::os_action(Msg::MenuCut.text(), Cut, OsAction::Cut),
        MenuItem::os_action(Msg::MenuCopy.text(), Copy, OsAction::Copy),
        MenuItem::os_action(Msg::MenuPaste.text(), Paste, OsAction::Paste),
        MenuItem::os_action(Msg::MenuSelectAll.text(), SelectAll, OsAction::SelectAll),
    ]);

    let is_en = clidb_gpui::i18n::english();
    let view_menu = Menu::new(Msg::MenuView.text()).items([
        MenuItem::action(Msg::MenuFullscreen.text(), ToggleFullscreen),
        MenuItem::separator(),
        MenuItem::action(Msg::MenuDarkMode.text(), ToggleDarkMode).checked(dark),
        MenuItem::separator(),
        MenuItem::submenu(Menu::new(Msg::Language.text()).items([
            MenuItem::action("Tiếng Việt", UseVietnamese).checked(!is_en),
            MenuItem::action("English", UseEnglish).checked(is_en),
        ])),
    ]);

    let window_menu = Menu::new(Msg::MenuWindow.text()).items([
        MenuItem::action(Msg::MenuMinimize.text(), MinimizeWindow),
        MenuItem::action(Msg::MenuZoom.text(), ZoomWindow),
        MenuItem::separator(),
        MenuItem::action(Msg::MenuCloseWindow.text(), CloseWindow),
    ]);

    #[cfg(target_os = "macos")]
    let help_menu = Menu::new(Msg::MenuHelp.text());
    #[cfg(not(target_os = "macos"))]
    let help_menu =
        Menu::new(Msg::MenuHelp.text()).items([MenuItem::action(about_label, OpenAbout)]);

    vec![
        #[cfg(target_os = "macos")]
        app_menu,
        file_menu,
        edit_menu,
        view_menu,
        window_menu,
        help_menu,
    ]
}

pub(super) fn sync(cx: &mut App) {
    let dark = cx.theme().is_dark();
    let menus = build_menus(dark);
    let owned: Vec<OwnedMenu> = build_menus(dark).into_iter().map(Menu::owned).collect();
    cx.set_menus(menus);
    set_window_menu(Msg::MenuWindow.text(), cx);
    GlobalState::global_mut(cx).set_app_menus(owned);
    if let Some(bar) = cx
        .try_global::<MenuBarSlot>()
        .and_then(|slot| slot.0.as_ref()?.upgrade())
    {
        bar.update(cx, |bar, cx| bar.reload(cx));
    }
}

pub(super) fn menu_bar(cx: &mut App) -> Option<Entity<AppMenuBar>> {
    #[cfg(target_os = "macos")]
    {
        let _ = cx;
        None
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(bar) = cx
            .try_global::<MenuBarSlot>()
            .and_then(|slot| slot.0.as_ref()?.upgrade())
        {
            return Some(bar);
        }
        let bar = AppMenuBar::new(cx);
        cx.default_global::<MenuBarSlot>().0 = Some(bar.downgrade());
        Some(bar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::component::set_locale;

    fn dark_mode_checked(menus: &[Menu]) -> Option<bool> {
        let view = menus
            .iter()
            .find(|m| m.name.as_ref() == Msg::MenuView.text())?;
        view.items.iter().find_map(|item| match item {
            MenuItem::Action { name, checked, .. } if name.as_ref() == Msg::MenuDarkMode.text() => {
                Some(*checked)
            }
            _ => None,
        })
    }

    #[test]
    fn menus_reflect_dark_mode_and_locale() {
        crate::test_locale::with_lock(|| {
            set_locale("vi");
            let light_vi = build_menus(false);
            let dark_vi = build_menus(true);
            assert_eq!(dark_mode_checked(&light_vi), Some(false));
            assert_eq!(dark_mode_checked(&dark_vi), Some(true));
            assert!(light_vi.iter().any(|m| m.name.as_ref() == "Hiển thị"));
            assert!(light_vi.iter().any(|m| m.name.as_ref() == "Cửa sổ"));
            let file_vi = light_vi
                .iter()
                .find(|m| m.name.as_ref() == Msg::MenuFile.text())
                .unwrap();
            assert!(file_vi.items.iter().any(|item| matches!(
                item,
                MenuItem::Action { name, .. } if name.as_ref() == Msg::Add.text()
            )));

            set_locale("en");
            let light_en = build_menus(false);
            assert_eq!(dark_mode_checked(&light_en), Some(false));
            assert!(light_en.iter().any(|m| m.name.as_ref() == "View"));
            assert!(light_en.iter().any(|m| m.name.as_ref() == "Window"));
        });
    }
}
