use super::*;
use gpui_kit::{Modifiers, ScrollStrategy};

pub(super) fn modifier(m: Modifiers) -> bool {
    (m.control || m.platform) && !m.alt && !m.shift && !m.function
}

// X11 may deliver repeated presses without setting is_held.
#[derive(Default)]
pub(super) struct Digits([bool; 9]);

impl Digits {
    fn index(key: &str) -> Option<usize> {
        let digit = key
            .strip_prefix("numpad")
            .or_else(|| key.strip_prefix("kp_"))
            .unwrap_or(key);
        let [n @ b'1'..=b'9'] = *digit.as_bytes() else {
            return None;
        };
        Some(usize::from(n - b'1'))
    }

    pub(super) fn release(&mut self, key: &str) {
        if let Some(index) = Self::index(key) {
            self.0[index] = false;
        }
    }

    fn shortcut(&mut self, event: &KeyDownEvent, commands: &[CliCommand]) -> Option<String> {
        if event.is_held || event.prefer_character_input || !modifier(event.keystroke.modifiers) {
            return None;
        }
        let index = Self::index(&event.keystroke.key)?;
        if std::mem::replace(&mut self.0[index], true) {
            return None;
        }
        commands.get(index).map(|c| c.id.clone())
    }
}

impl CommandPage {
    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.has_active_dialog(cx)
            || window.has_active_sheet(cx)
            || window.has_focused_input(cx)
        {
            return;
        }
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if cx.has_active_drag() {
            if key != "escape" {
                return;
            }
            cx.stop_active_drag(window);
            self.reorder.clear_drag();
        } else if let Some(id) = self.digits.shortcut(event, &self.commands) {
            if !self.reorder.saving && !matches!(self.output.status(&id), Some(Status::Running)) {
                self.dispatch(CommandAction::Run, &id, cx);
            }
        } else if key == "tab" && !m.control && !m.platform && !m.alt {
            if m.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
        } else if m == Modifiers::default() && key == "escape" {
            self.output.active = None;
            self.selected = None;
            if let Some(focus) = &self.focus {
                focus.focus(window, cx);
            }
        } else if m == Modifiers::default()
            && matches!(key, "up" | "down")
            && !self.commands.is_empty()
        {
            let last = self.commands.len() - 1;
            let current = self
                .commands
                .iter()
                .position(|c| self.selected.as_ref() == Some(&c.id));
            let index = if key == "up" {
                current.map_or(last, |i| i.saturating_sub(1))
            } else {
                current.map_or(0, |i| (i + 1).min(last))
            };
            self.output.active = None;
            self.selected = Some(self.commands[index].id.clone());
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
            if let Some(focus) = &self.focus {
                focus.focus(window, cx);
            }
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: gpui_kit::Keystroke {
                key: key.into(),
                modifiers: Modifiers {
                    control: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            is_held: false,
            prefer_character_input: false,
        }
    }

    #[test]
    fn ignores_repeats_and_resolves_current_order_on_each_press() {
        let mut commands = vec![
            super::super::tests::sample(1),
            super::super::tests::sample(2),
        ];
        let mut digits = Digits::default();
        let mut event = press("1");
        assert_eq!(digits.shortcut(&event, &commands).as_deref(), Some("id-1"));
        commands.reverse();
        assert_eq!(digits.shortcut(&event, &commands), None);
        digits.release("1");
        event.is_held = true;
        assert_eq!(digits.shortcut(&event, &commands), None);
        event.is_held = false;
        event.keystroke.modifiers = Modifiers {
            platform: true,
            ..Default::default()
        };
        assert_eq!(digits.shortcut(&event, &commands).as_deref(), Some("id-2"));
        commands.pop();
        assert_eq!(digits.shortcut(&press("2"), &commands), None);
    }

    #[test]
    fn only_unmodified_digits_with_control_or_meta() {
        for key in ["0", "10", "-1", "f1", "numpad0"] {
            assert_eq!(Digits::index(key), None);
        }
        for key in ["9", "numpad9", "kp_9"] {
            assert_eq!(Digits::index(key), Some(8));
        }
        let mut event = press("1");
        let commands = [super::super::tests::sample(1)];
        for m in [
            Modifiers::default(),
            Modifiers {
                control: true,
                shift: true,
                ..Default::default()
            },
            Modifiers {
                platform: true,
                alt: true,
                ..Default::default()
            },
        ] {
            event.keystroke.modifiers = m;
            assert_eq!(Digits::default().shortcut(&event, &commands), None);
        }
        let mut input = press("1");
        input.prefer_character_input = true;
        assert_eq!(Digits::default().shortcut(&input, &commands), None);
    }
}
