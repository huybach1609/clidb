mod keyboard;
mod output;
mod reorder;
use crate::{APP_ID, shell, theme};
use clidb_core::{CliCommand, Store};
use clidb_gpui::i18n::Msg;
use clidb_gpui::{
    command_delete_dialog::open_delete,
    command_form_view::{CommandOutcome, open_create, open_edit},
    execution::Status,
};
use gpui_kit::component::{
    Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    tooltip::Tooltip,
};
use gpui_kit::{
    Anchor, App, ClipboardItem, Context, Div, DragMoveEvent, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Stateful,
    StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle, WeakEntity, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, WindowExt as _, h_flex,
        menu::{DropdownMenu as _, PopupMenuItem},
        scroll::ScrollableElement as _,
    },
    div,
    prelude::FluentBuilder as _,
    px, uniform_list,
};
use reorder::{DragCommand, DropPosition, PersistOutcome, ReorderState};

pub(crate) struct CommandPage {
    digits: keyboard::Digits,
    focus: Option<gpui_kit::FocusHandle>,
    output: output::Output,
    reorder: ReorderState,
    commands: Vec<CliCommand>,
    error: Option<Msg>,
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
        let snapshot = dirs::data_dir().ok_or(Msg::DataDir).and_then(|dir| {
            Store::new(dir.join(APP_ID))
                .snapshot()
                .map_err(|_| Msg::ReadData)
        });
        let (commands, error) = match snapshot {
            Ok(commands) => (commands, None),
            Err(message) => (Vec::new(), Some(message)),
        };
        Self {
            digits: Default::default(),
            focus: None,
            output: Default::default(),
            reorder: Default::default(),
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
        let list = uniform_list("commands", self.commands.len(), move |range, window, cx| {
            let Some(page) = view.upgrade() else {
                return Vec::new();
            };
            let state = page.read(cx);
            let total = state.commands.len();
            let index_hint = window.is_window_active()
                && keyboard::modifier(window.modifiers())
                && !state.reorder.saving
                && state
                    .focus
                    .as_ref()
                    .is_some_and(|focus| focus.contains_focused(window, cx));
            let can_reorder = total > 1 && !state.reorder.saving;
            let wide = window.viewport_size().width >= px(1024.);
            range
                .filter_map(|i| {
                    state.commands.get(i).map(|command| {
                        let selected = state.selected.as_deref() == Some(&command.id);
                        row(
                            command,
                            i,
                            total,
                            index_hint && i < 9,
                            wide,
                            selected,
                            state.reorder.is_dragging(&command.id),
                            state.reorder.indicator_for(&command.id),
                            can_reorder,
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
            .pt_4()
            .pb_2()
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
                        theme::icon_button("copy-code", IconName::Copy, Msg::Copy.text()).on_click(
                            cx.listener(move |page, _, _, cx| {
                                page.dispatch(CommandAction::Copy, &id, cx)
                            }),
                        ),
                    )
                    .child(
                        theme::icon_button("close-code", IconName::X, Msg::CloseDetails.text())
                            .on_click(cx.listener(|page, _, _, cx| {
                                page.selected = None;
                                cx.notify();
                            })),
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
    fn commit_reorder(
        &mut self,
        next: Vec<CliCommand>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reorder.saving {
            return;
        }
        let Some(dir) = dirs::data_dir() else {
            self.reorder.error = Some(Msg::DataDir);
            self.reorder.clear_drag();
            cx.notify();
            return;
        };
        let previous = self.commands.clone();
        let ordered_ids: Vec<String> = next.iter().map(|c| c.id.clone()).collect();
        self.commands = next;
        let generation = self.reorder.begin_save();
        cx.notify();

        let pending = cx.background_executor().spawn(async move {
            reorder::persist_order(&Store::new(dir.join(APP_ID)), &ordered_ids)
        });
        let view = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let result = pending.await;
                let _ = cx.update(|window, cx| {
                    let mut notice = None;
                    let _ = view.update(cx, |page, cx| match result {
                        PersistOutcome::Saved => {
                            if page.reorder.finish_save(generation, None) {
                                cx.notify();
                            }
                        }
                        PersistOutcome::Recovered { backup, snapshot } => {
                            if page.reorder.finish_save(generation, None) {
                                notice = Some(reorder::recovery_notice(&backup));
                                page.apply_outcome(CommandOutcome::Recovered { backup, snapshot });
                                cx.notify();
                            }
                        }
                        PersistOutcome::Failed { message, snapshot } => {
                            if page.reorder.finish_save(generation, Some(message)) {
                                page.commands = snapshot.unwrap_or(previous);
                                cx.notify();
                            }
                        }
                    });
                    if let Some(message) = notice {
                        window.open_alert_dialog(cx, move |dialog, _, _| {
                            dialog
                                .title(Msg::Backup.text())
                                .description(message.clone())
                                .ok_text(Msg::Close.text())
                                .centered()
                        });
                    }
                });
            })
            .detach();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let fresh = Self::load();
        self.reorder.invalidate();
        self.commands = fresh.commands;
        self.error = fresh.error;
        self.scroll = fresh.scroll;
        self.selected = None;
        cx.notify();
    }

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
                self.error = snapshot.is_err().then_some(Msg::ReadData);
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
        // A popup item disappears on activation. Restore to the stable page
        // instead of handing the dialog a weak reference to that item.
        if !matches!(action, FormAction::Create)
            && let Some(focus) = &self.focus
        {
            focus.focus(window, cx);
        }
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

#[allow(clippy::too_many_arguments)]
fn row(
    command: &CliCommand,
    index: usize,
    total: usize,
    hint: bool,
    wide: bool,
    selected: bool,
    dragging: bool,
    drop_indicator: Option<DropPosition>,
    can_reorder: bool,
    status: Option<&Status>,
    page: WeakEntity<CommandPage>,
    cx: &App,
) -> Stateful<Div> {
    let id = command.id.clone();
    let row_id = id.clone();
    let form_view = page.clone();
    let form_id = id.clone();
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
    let drag_view = page.clone();
    let drag_id = id.clone();
    let drag_name = command.name.clone();
    let move_view = page.clone();
    let move_id = id.clone();
    let leave_view = page.clone();
    let drop_view = page.clone();
    let drop_id = id.clone();
    let menu = theme::icon_button(
        format!("menu-{id}"),
        IconName::Ellipsis,
        format!("{} {}", Msg::Actions.text(), command.name),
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
        let step_item = |label: &'static str, icon, delta: isize, disabled: bool| {
            let view = menu_view.clone();
            let id = menu_id.clone();
            PopupMenuItem::new(label)
                .icon(Icon::new(icon))
                .disabled(disabled)
                .on_click(move |_, window, cx| {
                    let _ = view.update(cx, |page, cx| {
                        if let Some(next) = reorder::plan_step(&page.commands, &id, delta) {
                            page.commit_reorder(next, window, cx);
                        }
                    });
                })
        };
        let form_item = |label: String, icon, action: fn(String) -> FormAction| {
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
                Msg::Hide.text()
            } else {
                Msg::Show.text()
            },
            IconName::Terminal,
            CommandAction::Inspect,
        ))
        .item(item(Msg::Copy.text(), IconName::Copy, CommandAction::Copy))
        .separator()
        .item(step_item(
            Msg::Up.text(),
            IconName::ArrowUp,
            -1,
            index == 0 || !can_reorder,
        ))
        .item(step_item(
            Msg::Down.text(),
            IconName::ArrowDown,
            1,
            index + 1 >= total || !can_reorder,
        ))
        .separator()
        .item(item(
            if running {
                Msg::Progress.text()
            } else {
                Msg::Run.text()
            },
            IconName::Play,
            run_action,
        ))
        .when(has_output && !running, |menu| {
            menu.item(item(
                Msg::Output.text(),
                IconName::Terminal,
                CommandAction::Show,
            ))
        })
        .item(form_item(
            format!("{}…", Msg::Edit.text()),
            IconName::Pencil,
            FormAction::Edit,
        ))
        .item(
            form_item(
                format!("{}…", Msg::Delete.text()),
                IconName::Trash,
                FormAction::Delete,
            )
            .danger(),
        )
    });
    let theme = cx.theme();
    let indicator_color = theme.primary;
    let handle = div()
        .id(format!("drag-{drag_id}"))
        .flex()
        .items_center()
        .justify_center()
        .h_full()
        .px_1()
        .flex_shrink_0()
        .text_color(theme.muted_foreground.opacity(0.6))
        .when(can_reorder, |handle| {
            handle
                .cursor_grab()
                .hover(|s| s.text_color(theme.foreground))
                .on_drag(
                    DragCommand {
                        id: drag_id,
                        name: drag_name,
                    },
                    move |drag, _, _, cx| {
                        let _ = drag_view.update(cx, |page, cx| {
                            page.reorder.start_drag(drag.id.clone());
                            cx.notify();
                        });
                        reorder::preview(drag.name.clone(), cx)
                    },
                )
        })
        .child(Icon::new(IconName::GripVertical).size_4());
    let pill = || {
        h_flex()
            .flex_shrink_0()
            .gap_1()
            .px_1p5()
            .rounded_full()
            .text_xs()
    };
    let tooltip_command = command.command.clone();
    let card_bg = if theme.is_dark() {
        theme.muted.opacity(0.5)
    } else {
        theme.background
    };
    let title = h_flex()
        .id(format!("inspect-{id}"))
        .h_full()
        .flex_1()
        .min_w_0()
        .gap_2()
        .on_click(move |_, _, cx| {
            let _ = page.update(cx, |page, cx| {
                page.dispatch(CommandAction::Inspect, &id, cx)
            });
        })
        .child(
            div()
                .id("name")
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(command.name.clone())
                // As in the Tauri build, the command shows on hover.
                .tooltip(move |window, cx| {
                    let text = tooltip_command.clone();
                    Tooltip::element(move |_, cx| {
                        theme::code(cx)
                            .max_w(gpui_kit::rems(32.))
                            .max_h(gpui_kit::rems(11.))
                            .overflow_hidden()
                            .child(text.clone())
                    })
                    .build(window, cx)
                }),
        )
        .when(command.requires_root, |title| {
            title.child(
                pill()
                    .bg(theme.danger.opacity(0.15))
                    .text_color(theme.danger)
                    .child(Icon::new(IconName::ShieldAlert).size_3())
                    .child("SUDO"),
            )
        })
        .when(!command.envs.is_empty(), |title| {
            title.child(
                pill()
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.muted_foreground)
                    .child("Env"),
            )
        })
        .when(hint, |title| {
            title.child(
                theme::code(cx)
                    .flex_shrink_0()
                    .px_1p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.muted)
                    .text_xs()
                    .child((index + 1).to_string()),
            )
        })
        .when(running, |title| {
            title.child(
                pill()
                    .bg(theme.success.opacity(0.15))
                    .text_color(theme.success)
                    .child(Icon::new(IconName::LoaderCircle).size_3())
                    .child(Msg::Running.text()),
            )
        });
    let form_button = |key: &str, icon, label: Msg, color, action: fn(String) -> FormAction| {
        let view = form_view.clone();
        let id = form_id.clone();
        theme::icon_button(format!("{key}-{id}"), icon, label.text())
            .icon(Icon::new(icon).text_color(color))
            .disabled(running)
            .on_click(move |_, window, cx| {
                let _ = view.update(cx, |page, cx| page.form(action(id.clone()), window, cx));
            })
    };
    let actions = h_flex()
        .flex_shrink_0()
        .gap_1()
        .pl_2()
        .border_l_1()
        .border_color(theme.border)
        .child(
            theme::icon_button(
                format!("run-{run_id}"),
                IconName::Play,
                if running {
                    Msg::Progress.text()
                } else {
                    Msg::RunCommand.text()
                },
            )
            .icon(
                Icon::new(if running {
                    IconName::Terminal
                } else {
                    IconName::Play
                })
                .text_color(theme.success),
            )
            .on_click(move |_, _, cx| {
                let _ = run_view.update(cx, |page, cx| page.dispatch(run_action, &run_id, cx));
            }),
        )
        .when(wide, |actions| {
            actions
                .child(form_button(
                    "edit",
                    IconName::PencilRuler,
                    Msg::Edit,
                    theme.muted_foreground,
                    FormAction::Edit,
                ))
                .child(form_button(
                    "delete",
                    IconName::Trash,
                    Msg::Delete,
                    theme.danger,
                    FormAction::Delete,
                ))
        })
        .child(menu);
    let card = h_flex()
        .size_full()
        .gap_2()
        .pl_2()
        .pr_2()
        .rounded(theme.radius_lg)
        .border_1()
        .border_color(theme.border)
        .bg(card_bg)
        .hover(|s| s.border_color(theme.primary.opacity(0.4)))
        .when(selected, |card| {
            card.border_color(theme.primary.opacity(0.6))
        })
        .when(running, |card| {
            card.border_color(theme.success.opacity(0.6))
                .bg(theme.success.opacity(0.05))
        })
        .child(handle)
        .child(title)
        .child(actions);
    // Rows share one height in the virtual list; the bottom padding is the gap.
    div()
        .id(format!("row-{row_id}"))
        .relative()
        .w_full()
        .h(gpui_kit::rems(3.75))
        .px_5()
        .pb_2()
        .when(dragging, |row| row.opacity(0.45))
        .when(can_reorder, |row| {
            row.on_drag_move::<DragCommand>(move |event: &DragMoveEvent<DragCommand>, _, cx| {
                let target_id = move_id.clone();
                if event.bounds.contains(&event.event.position) {
                    let midpoint = event.bounds.origin.y + event.bounds.size.height / 2.0;
                    let position = if event.event.position.y < midpoint {
                        DropPosition::Before
                    } else {
                        DropPosition::After
                    };
                    let dragged_id = event.drag(cx).id.clone();
                    let _ = move_view.update(cx, |page, cx| {
                        if page.reorder.update_target(
                            &page.commands,
                            &dragged_id,
                            &target_id,
                            position,
                        ) {
                            cx.notify();
                        }
                    });
                } else {
                    let _ = leave_view.update(cx, |page, cx| {
                        if page.reorder.leave_target(&target_id) {
                            cx.notify();
                        }
                    });
                }
            })
            .can_drop(move |drag, _, _| drag.is::<DragCommand>())
            .on_drop::<DragCommand>(move |drag, window, cx| {
                let _ = drop_view.update(cx, |page, cx| {
                    if let Some(position) = page.reorder.indicator_for(&drop_id)
                        && let Some(next) =
                            reorder::plan_drop(&page.commands, &drag.id, &drop_id, position)
                    {
                        page.commit_reorder(next, window, cx);
                        return;
                    }
                    if page.reorder.clear_drag() {
                        cx.notify();
                    }
                });
            })
        })
        .when_some(drop_indicator, |row, position| {
            row.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .h(px(2.))
                    .bg(indicator_color)
                    .map(|bar| match position {
                        DropPosition::Before => bar.top_0(),
                        DropPosition::After => bar.bottom_0(),
                    }),
            )
        })
        .child(card)
}

impl Render for CommandPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !cx.has_active_drag() {
            self.reorder.clear_drag();
        }
        let has_list = self.error.is_none() && !self.commands.is_empty();
        let narrow = window.viewport_size().width < px(520.);
        let header_actions = h_flex()
            .gap_1()
            .child(
                theme::icon_button("reload", IconName::RefreshCw, Msg::Reload.text())
                    .on_click(cx.listener(|page, _, _, cx| page.reload(cx))),
            )
            // The empty state has its own primary button.
            .when(has_list, |bar| {
                bar.child(
                    Button::new("create")
                        .small()
                        .primary()
                        .icon(Icon::new(IconName::Plus))
                        .when(!narrow, |button| button.label(Msg::Add.text()))
                        .accessibility_label(Msg::Add.text())
                        .on_click(cx.listener(|page, _, window, cx| {
                            page.form(FormAction::Create, window, cx)
                        })),
                )
            });
        let error_banner = self.reorder.error.map(|message| {
            let message = message.text();
            h_flex()
                .flex_shrink_0()
                .gap_2()
                .px_5()
                .py_2()
                .bg(cx.theme().danger.opacity(0.08))
                .border_b_1()
                .border_color(cx.theme().danger.opacity(0.25))
                .text_sm()
                .text_color(cx.theme().danger)
                .child(Icon::new(IconName::CircleAlert).size_4())
                .child(div().flex_1().min_w_0().child(message))
                .child(
                    theme::icon_button("dismiss-reorder-error", IconName::X, Msg::Dismiss.text())
                        .on_click(cx.listener(|page, _, _, cx| {
                            page.reorder.dismiss_error();
                            cx.notify();
                        })),
                )
        });
        let initial = self.focus.is_none();
        let focus = self.focus.get_or_insert_with(|| cx.focus_handle());
        if initial && window.focused(cx).is_none() && !window.has_active_dialog(cx) {
            focus.focus(window, cx);
        }
        // The badge gives way to the title in narrow windows.
        let count = (self.error.is_none() && !narrow).then_some(self.commands.len());
        let frame = shell::frame(count, header_actions, cx)
            .track_focus(focus)
            .on_modifiers_changed(cx.listener(
                |page, event: &gpui_kit::ModifiersChangedEvent, _, cx| {
                    if !event.modifiers.control && !event.modifiers.platform {
                        page.digits = Default::default();
                    }
                    cx.notify();
                },
            ))
            .on_key_up(cx.listener(|page, event: &gpui_kit::KeyUpEvent, _, _| {
                page.digits.release(&event.keystroke.key)
            }))
            .on_key_down(cx.listener(Self::key_down))
            .children(error_banner);
        if self.commands.is_empty() {
            let is_error = self.error.is_some();
            let theme = cx.theme();
            let icon = if is_error {
                Icon::new(IconName::FileCode)
                    .size_6()
                    .text_color(theme.danger)
            } else {
                Icon::new(IconName::SquareTerminal)
                    .size_6()
                    .text_color(theme.primary)
            };
            let action =
                if is_error {
                    Button::new("empty-reload")
                        .outline()
                        .icon(Icon::new(IconName::RefreshCw))
                        .label(Msg::Reload.text())
                        .on_click(cx.listener(|page, _, _, cx| page.reload(cx)))
                } else {
                    Button::new("empty-create")
                        .primary()
                        .icon(Icon::new(IconName::Plus))
                        .label(Msg::Add.text())
                        .on_click(cx.listener(|page, _, window, cx| {
                            page.form(FormAction::Create, window, cx)
                        }))
                };
            return frame
                .child(
                    shell::content()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .p_8()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size_12()
                                .rounded_lg()
                                .bg(theme.muted)
                                .child(icon),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.error.unwrap_or(Msg::Empty).text()),
                        )
                        .child(
                            div()
                                .max_w(gpui_kit::rems(24.))
                                .text_center()
                                .text_color(theme.muted_foreground)
                                .text_sm()
                                .child(if is_error {
                                    Msg::CheckFile.text()
                                } else {
                                    Msg::First.text()
                                }),
                        )
                        .child(div().pt_1().child(action)),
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

    pub(super) fn sample(i: usize) -> CliCommand {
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
            digits: Default::default(),
            focus: None,
            output: Default::default(),
            reorder: Default::default(),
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
