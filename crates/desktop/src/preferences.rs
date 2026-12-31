use crate::{APP_ID, theme};
use clidb_gpui::i18n::{Msg, english};
use gpui_kit::{
    Anchor, App, Window,
    assets::IconName,
    component::{
        Sizable as _, ThemeMode, WindowExt as _,
        button::{Button, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
        set_locale,
    },
};
use std::{fs, path::PathBuf};

fn folder() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join(APP_ID).join("gpui"))
}

fn read_preferences(folder: Option<PathBuf>) -> (&'static str, Option<ThemeMode>) {
    let read = |key: &str| fs::read_to_string(folder.as_ref()?.join(key)).ok();
    let language = match read("language").as_deref() {
        Some("en") => "en",
        _ => "vi",
    };
    let mode = match read("theme").as_deref() {
        Some("dark") => Some(ThemeMode::Dark),
        Some("light") => Some(ThemeMode::Light),
        _ => None,
    };
    (language, mode)
}

pub fn restore(cx: &mut App) {
    let (language, mode) = read_preferences(folder());
    set_locale(language);
    theme::init(mode, cx);
}

pub fn save(key: &str, value: &str, window: &mut Window, cx: &mut App) {
    let written = folder().is_some_and(|dir| {
        fs::create_dir_all(&dir)
            .and_then(|_| fs::write(dir.join(key), value))
            .is_ok()
    });
    if !written {
        window.open_alert_dialog(cx, |dialog, _, _| {
            dialog
                .centered()
                .title(Msg::PreferencesError.text())
                .ok_text(Msg::Close.text())
        });
    }
}

pub fn language() -> impl gpui_kit::IntoElement {
    Button::new("language")
        .small()
        .ghost()
        .label(if english() { "EN" } else { "VI" })
        .accessibility_label(Msg::Language.text())
        .tooltip(Msg::Language.text())
        .dropdown_menu_with_anchor(Anchor::TopRight, |menu, _, _| {
            let item = |code: &'static str, label: &'static str| {
                PopupMenuItem::new(label)
                    .checked(english() == (code == "en"))
                    .on_click(move |_, window, cx| {
                        set_locale(code);
                        crate::system::sync_menus(cx);
                        cx.refresh_windows();
                        save("language", code, window, cx);
                    })
            };
            menu.item(item("vi", "Tiếng Việt"))
                .item(item("en", "English"))
        })
}

pub fn open_about(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |dialog, _, _| {
        dialog
            .centered()
            .title(format!("{} CLIDB", Msg::About.text()))
            .description(format!(
                "{} {}\n\n{}",
                Msg::Version.text(),
                env!("CARGO_PKG_VERSION"),
                Msg::Blurb.text()
            ))
            .show_cancel(true)
            .cancel_text(Msg::Close.text())
            .ok_text("GitHub")
            .on_cancel(|_, _, _| true)
            .on_ok(|_, _, cx| {
                cx.open_url("https://github.com/huybach1609/clidb");
                true
            })
    });
}

pub fn about() -> Button {
    theme::icon_button("about", IconName::Info, Msg::About.text()).on_click(|_, window, cx| {
        open_about(window, cx);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_and_theme_restore_independently() {
        let dir = std::env::temp_dir().join(format!("clidb-prefs-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let read = || read_preferences(Some(dir.clone()));
        assert_eq!(read(), ("vi", None));
        fs::write(dir.join("language"), "en").unwrap();
        fs::write(dir.join("theme"), "dark").unwrap();
        assert_eq!(read(), ("en", Some(ThemeMode::Dark)));
        fs::write(dir.join("theme"), "unknown").unwrap();
        assert_eq!(read(), ("en", None));
        fs::write(dir.join("language"), "unknown").unwrap();
        fs::write(dir.join("theme"), "light").unwrap();
        assert_eq!(read(), ("vi", Some(ThemeMode::Light)));
        fs::remove_dir_all(dir).unwrap();
    }
}
