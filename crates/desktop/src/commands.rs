mod output;
use crate::{APP_ID, shell, theme};
use clidb_core::{CliCommand, Store};
use clidb_gpui::{
    command_delete_dialog::open_delete,
    command_form_view::{CommandOutcome, open_create, open_edit},
    execution::Status,
};
use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
};
use gpui_kit::{
    Anchor, App, ClipboardItem, Context, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, WeakEntity, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, h_flex,
        menu::{DropdownMenu as _, PopupMenuItem},
        scroll::ScrollableElement as _,
    },
    div,
    prelude::FluentBuilder as _,
    uniform_list,
};

pub(crate) struct CommandPage {
    output: output::Output,
    commands: Vec<CliCommand>,
    error: Option<&'static str>,
    selected: Option<String>,
    scroll: UniformListScrollHandle,
}

#[derive(Clone, Copy)]
enum CommandAction {
    Run,
    Show,
    Inspect,
    Copy,
}

fn find<'a>(commands: &'a [CliCommand], id: &str) -> Option<&'a CliCommand> {
    commands.iter().find(|command| command.id == id)
}

impl CommandPage {
    pub(crate) fn load() -> Self {
        let snapshot = dirs::data_dir()
            .ok_or("Không tìm thấy thư mục dữ liệu")
            .and_then(|dir| {
                Store::new(dir.join(APP_ID))
                    .snapshot()
                    .map_err(|_| "Không đọc được data.json")
            });
        let (commands, error) = match snapshot {
            Ok(commands) => (commands, None),
            Err(message) => (Vec::new(), Some(message)),
        };
        Self {
            output: Default::default(),
            commands,
            error,
            selected: None,
            scroll: UniformListScrollHandle::new(),
        }
    }

    // Resolve at click time so an old menu can never target a different row after reload.
    fn dispatch(&mut self, action: CommandAction, id: &str, cx: &mut Context<Self>) {
        let Some(command) = find(&self.commands, id) else {
            return;
        };
        match action {
            CommandAction::Run | CommandAction::Show => {
                self.selected = None;
                self.output
                    .open(command, matches!(action, CommandAction::Run), cx);
            }
            CommandAction::Inspect => {
                self.output.active = None;
                self.selected = (self.selected.as_deref() != Some(id)).then(|| command.id.clone());
                cx.notify();
            }
            CommandAction::Copy => {
                cx.write_to_clipboard(ClipboardItem::new_string(command.command.clone()))
            }
        }
    }

    fn list(&self, cx: &Context<Self>) -> Div {
        let view = cx.weak_entity();
        let list = uniform_list("commands", self.commands.len(), move |range, _, cx| {
            let Some(page) = view.upgrade() else {
                return Vec::new();
            };
            let state = page.read(cx);
            range
                .filter_map(|i| {
                    state.commands.get(i).map(|command| {
                        let selected = state.selected.as_deref() == Some(&command.id);
                        row(
                            command,
                            selected,
                            state.output.status(&command.id),
                            view.clone(),
                            cx,
                        )
                    })
                })
                .collect()
        })
        .size_full()
        .track_scroll(&self.scroll);
        shell::content()
            .relative()
            .child(list)
            .vertical_scrollbar(&self.scroll)
    }

    fn details(&self, command: &CliCommand, cx: &Context<Self>) -> Div {
        let id = command.id.clone();
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .max_h(gpui_kit::relative(0.45))
            .px_5()
            .py_3()
            .gap_2()
            .bg(cx.theme().muted)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Terminal)
                            .size_4()
                            .text_color(cx.theme().primary),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(command.name.clone()),
                    )
                    .child(
                        theme::icon_button("copy-code", IconName::Copy, "Sao chép lệnh").on_click(
                            cx.listener(move |page, _, _, cx| {
                                page.dispatch(CommandAction::Copy, &id, cx)
                            }),
                        ),
                    )
                    .child(
                        theme::icon_button("close-code", IconName::X, "Đóng chi tiết").on_click(
                            cx.listener(|page, _, _, cx| {
                                page.selected = None;
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(
                theme::code(cx)
                    .id(format!("code-{}", command.id))
                    .min_h_0()
                    .overflow_scroll()
                    .child(command.command.clone()),
            )
    }
}

enum FormAction {
    Create,
    Edit(String),
    Delete(String),
}

impl CommandPage {
    fn apply_outcome(&mut self, outcome: CommandOutcome) {
        match outcome {
            CommandOutcome::Saved(command) => {
                if let Some(current) = self.commands.iter_mut().find(|c| c.id == command.id) {
                    if *current != command {
                        self.output.forget(&command.id);
                    }
                    *current = command;
                } else {
                    self.commands.push(command);
                    self.scroll.scroll_to_bottom();
                }
            }
            CommandOutcome::Deleted(id) => {
                self.commands.retain(|c| c.id != id);
                if self.selected.as_deref() == Some(&id) {
                    self.selected = None;
                }
                self.output.forget(&id);
            }
            CommandOutcome::Recovered { snapshot, .. } => {
                self.error = snapshot.is_err().then_some("Không đọc được data.json");
                self.commands = snapshot.unwrap_or_default();
                self.selected = None;
                self.scroll = UniformListScrollHandle::new();
            }
            CommandOutcome::Cancelled => {}
        }
    }

    fn form(&self, action: FormAction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = dirs::data_dir() else { return };
        let store = Store::new(dir.join(APP_ID));
        let page = cx.weak_entity();
        let done = move |outcome, _: &mut Window, cx: &mut App| {
            let _ = page.update(cx, |page, cx| {
                page.apply_outcome(outcome);
                cx.notify();
            });
        };
        match &action {
            FormAction::Create => open_create(store, window, cx, done),
            FormAction::Edit(id) | FormAction::Delete(id) => {
                if matches!(self.output.status(id), Some(Status::Running)) {
                    return;
                }
                let Some(command) = find(&self.commands, id) else {
                    return;
                };
                if matches!(action, FormAction::Edit(_)) {
                    open_edit(store, command, window, cx, done);
                } else {
                    open_delete(store, command, window, cx, done);
                }
            }
        }
    }
}

fn row(
    command: &CliCommand,
    selected: bool,
    status: Option<&Status>,
    page: WeakEntity<CommandPage>,
    cx: &App,
) -> Div {
    let id = command.id.clone();
    let running = matches!(status, Some(Status::Running));
    let run_action = if running {
        CommandAction::Show
    } else {
        CommandAction::Run
    };
    let has_output = status.is_some();
    let run_view = page.clone();
    let run_id = id.clone();
    let menu_view = page.clone();
    let menu_id = id.clone();
    let menu = theme::icon_button(
        format!("menu-{id}"),
        IconName::Ellipsis,
        format!("Thao tác với {}", command.name),
    )
    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
        let item = |label: &'static str, icon, action| {
            let view = menu_view.clone();
            let id = menu_id.clone();
            PopupMenuItem::new(label)
                .icon(Icon::new(icon))
                .on_click(move |_, _, cx| {
                    let _ = view.update(cx, |page, cx| page.dispatch(action, &id, cx));
                })
        };
        let form_item = |label: &'static str, icon, action: fn(String) -> FormAction| {
            let view = menu_view.clone();
            let id = menu_id.clone();
            PopupMenuItem::new(label)
                .icon(Icon::new(icon))
                .disabled(running)
                .on_click(move |_, window, cx| {
                    let _ = view.update(cx, |page, cx| page.form(action(id.clone()), window, cx));
                })
        };
        menu.item(item(
            if selected {
                "Ẩn chi tiết"
            } else {
                "Xem chi tiết"
            },
            IconName::Terminal,
            CommandAction::Inspect,
        ))
        .item(item("Sao chép lệnh", IconName::Copy, CommandAction::Copy))
        .separator()
        .item(item(
            if running {
                "Xem tiến trình"
            } else {
                "Chạy"
            },
            IconName::Play,
            run_action,
        ))
        .when(has_output && !running, |menu| {
            menu.item(item("Xem kết quả", IconName::Terminal, CommandAction::Show))
        })
        .item(form_item("Sửa", IconName::Pencil, FormAction::Edit))
        .item(form_item("Xóa", IconName::Trash, FormAction::Delete).danger())
    });
    let theme = cx.theme();
    h_flex()
        .w_full()
        .h(gpui_kit::rems(3.5))
        .gap_2()
        .px_5()
        .border_b_1()
        .border_color(theme.border)
        .when(selected, |row| row.bg(theme.primary.opacity(0.09)))
        .child(
            h_flex()
                .id(format!("inspect-{id}"))
                .h_full()
                .flex_1()
                .min_w_0()
                .gap_3()
                .cursor_pointer()
                .hover(|s| s.text_color(theme.primary))
                .on_click(move |_, _, cx| {
                    let _ = page.update(cx, |page, cx| {
                        page.dispatch(CommandAction::Inspect, &id, cx)
                    });
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size_8()
                        .flex_shrink_0()
                        .rounded_md()
                        .bg(theme.primary.opacity(0.1))
                        .text_color(theme.primary)
                        .child(Icon::new(IconName::Terminal).size_4()),
                )
                .child(
                    div()
                        .truncate()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(command.name.clone()),
                ),
        )
        .when(command.requires_root, |row| {
            row.child(
                h_flex()
                    .gap_1()
                    .text_xs()
                    .text_color(theme.danger)
                    .child(Icon::new(IconName::ShieldCheck).size_3())
                    .child("Sudo"),
            )
        })
        .when(!command.envs.is_empty(), |row| {
            row.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} biến", command.envs.len())),
            )
        })
        .when(running, |row| {
            row.child(div().text_xs().text_color(theme.primary).child("Đang chạy"))
        })
        .child(
            theme::icon_button(
                format!("run-{run_id}"),
                if running {
                    IconName::Terminal
                } else {
                    IconName::Play
                },
                if running {
                    "Xem tiến trình"
                } else {
                    "Chạy lệnh"
                },
            )
            .on_click(move |_, _, cx| {
                let _ = run_view.update(cx, |page, cx| page.dispatch(run_action, &run_id, cx));
            }),
        )
        .child(menu)
}

impl Render for CommandPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toolbar = shell::toolbar(cx).child(
            h_flex()
                .gap_3()
                .when(self.error.is_none(), |bar| {
                    bar.child(
                        theme::code(cx)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.commands.len().to_string()),
                    )
                })
                .child(
                    theme::icon_button("reload", IconName::RefreshCw, "Tải lại danh sách")
                        .on_click(cx.listener(|page, _, _, cx| {
                            let fresh = Self::load();
                            page.commands = fresh.commands;
                            page.error = fresh.error;
                            page.scroll = fresh.scroll;
                            page.selected = None;
                            cx.notify();
                        })),
                )
                .when(self.error.is_none(), |bar| {
                    bar.child(
                        Button::new("create")
                            .small()
                            .primary()
                            .icon(Icon::new(IconName::Plus))
                            .label("Thêm lệnh")
                            .on_click(cx.listener(|page, _, window, cx| {
                                page.form(FormAction::Create, window, cx)
                            })),
                    )
                }),
        );
        let frame = shell::frame(cx).child(toolbar);
        if self.commands.is_empty() {
            return frame
                .child(
                    shell::content()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .p_4()
                        .child(
                            Icon::new(if self.error.is_some() {
                                IconName::FileCode
                            } else {
                                IconName::SquareTerminal
                            })
                            .size_8()
                            .text_color(cx.theme().primary),
                        )
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.error.unwrap_or("Chưa có lệnh nào")),
                        )
                        .child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .text_sm()
                                .child(if self.error.is_some() {
                                    "Kiểm tra tệp dữ liệu rồi tải lại."
                                } else {
                                    "Chọn “Thêm lệnh” để tạo lệnh đầu tiên."
                                }),
                        ),
                )
                .children(self.output.panel(cx));
        }
        let selected = self
            .selected
            .as_deref()
            .and_then(|id| find(&self.commands, id));
        frame
            .child(self.list(cx))
            .children(self.output.panel(cx))
            .when_some(selected, |frame, command| {
                frame.child(self.details(command, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(i: usize) -> CliCommand {
        CliCommand {
            id: format!("id-{i}"),
            name: "Kiểm tra dịch vụ".into(),
            command: format!("echo {i}"),
            requires_root: false,
            envs: Default::default(),
        }
    }

    #[test]
    fn same_name_and_reorder_never_change_a_menu_target() {
        let mut commands = vec![sample(0), sample(1)];
        let menu_id = commands[1].id.clone();
        commands.reverse();
        assert_eq!(find(&commands, &menu_id).unwrap().command, "echo 1");
        commands.remove(0);
        assert!(find(&commands, &menu_id).is_none());
    }

    #[test]
    fn empty_and_large_snapshots_resolve_by_id() {
        assert!(find(&[], "id-0").is_none());
        let commands: Vec<_> = (0..1000).map(sample).collect();
        assert_eq!(find(&commands, "id-999").unwrap().command, "echo 999");
    }

    #[test]
    fn dialog_results_update_only_the_target_id_and_preserve_order() {
        let mut page = CommandPage {
            commands: vec![sample(1), sample(2)],
            error: None,
            selected: Some("id-2".into()),
            output: Default::default(),
            scroll: UniformListScrollHandle::new(),
        };
        page.apply_outcome(CommandOutcome::Cancelled);
        assert_eq!(page.commands, [sample(1), sample(2)]);
        let mut edit = sample(2);
        edit.name = "Đã sửa".into();
        page.apply_outcome(CommandOutcome::Saved(edit.clone()));
        page.apply_outcome(CommandOutcome::Saved(sample(3)));
        assert_eq!(page.commands, [sample(1), edit, sample(3)]);
        page.apply_outcome(CommandOutcome::Deleted("id-2".into()));
        assert!(page.selected.is_none());
        assert_eq!(page.commands, [sample(1), sample(3)]);
    }
}
