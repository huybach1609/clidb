//! Window-scoped command forms. The caller refreshes its list after a successful write.
use crate::command_form::{CommandDraft, EnvRow, FormError};
use crate::i18n::Msg;
use clidb_core::{CliCommand, CommandError, Store};
use gpui_kit::{
    App, AppContext as _, Div, Entity, Focusable as _, FontWeight, InteractiveElement as _,
    ParentElement as _, Styled as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        dialog::DialogId,
        h_flex,
        input::{IndentInline, Input, InputState, OutdentInline, Textarea, TextareaState},
        v_flex,
    },
    div, px,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

pub enum CommandOutcome {
    Saved(CliCommand),
    Deleted(String),
    Recovered {
        backup: std::path::PathBuf,
        snapshot: Result<Vec<CliCommand>, CommandError>,
    },
    Cancelled,
}

type Callback = Box<dyn FnOnce(CommandOutcome, &mut Window, &mut App)>;

pub(super) enum Mutation {
    Create(CliCommand),
    Update(CliCommand),
    Delete(String),
}

impl Mutation {
    fn apply(self, store: &Store) -> Result<CommandOutcome, CommandError> {
        match self.persist(store) {
            Err(CommandError {
                recovery_backup: Some(backup),
                ..
            }) => Ok(CommandOutcome::Recovered {
                backup,
                snapshot: store.snapshot(),
            }),
            result => result,
        }
    }

    fn persist(self, store: &Store) -> Result<CommandOutcome, CommandError> {
        match self {
            Self::Create(command) => {
                store.create(command.clone())?;
                Ok(CommandOutcome::Saved(command))
            }
            Self::Update(command) => {
                store.update(command.clone())?;
                Ok(CommandOutcome::Saved(command))
            }
            Self::Delete(id) => {
                store.delete(&id)?;
                Ok(CommandOutcome::Deleted(id))
            }
        }
    }
}

/// One submission gate shared by keyboard actions, footer buttons and dismissal.
pub(super) struct Session {
    store: Arc<Store>,
    callback: RefCell<Option<Callback>>,
    pub(super) dialog: Cell<Option<DialogId>>,
    busy: Cell<bool>,
    error: Cell<Option<&'static str>>,
}

impl Session {
    pub(super) fn new(store: Store, callback: Callback) -> Rc<Self> {
        Rc::new(Self {
            store: Arc::new(store),
            callback: RefCell::new(Some(callback)),
            dialog: Cell::new(None),
            busy: Cell::new(false),
            error: Cell::new(None),
        })
    }

    pub(super) fn busy(&self) -> bool {
        self.busy.get() || self.callback.borrow().is_none()
    }

    fn complete(&self, outcome: CommandOutcome, window: &mut Window, cx: &mut App) {
        let callback = self.callback.take();
        if let Some(callback) = callback {
            if let Some(id) = self.dialog.take() {
                window.close_dialog_by_id(id, cx);
            }
            callback(outcome, window, cx);
        }
    }

    pub(super) fn cancel(&self, window: &mut Window, cx: &mut App) {
        if !self.busy() {
            self.complete(CommandOutcome::Cancelled, window, cx);
        }
    }

    pub(super) fn submit(self: &Rc<Self>, change: Mutation, window: &mut Window, cx: &mut App) {
        if self.busy() {
            return;
        }
        self.busy.set(true);
        self.error.set(None);
        window.refresh();
        let store = self.store.clone();
        let pending = cx.background_spawn(async move { change.apply(&store) });
        let session = self.clone();
        window
            .spawn(cx, async move |cx| {
                let result = pending.await;
                let _ = cx.update(|window, cx| match result {
                    Ok(outcome) => {
                        let notice = match &outcome {
                            CommandOutcome::Recovered { backup, .. } => {
                                Some(format!("{} {}", Msg::Recovered.text(), backup.display()))
                            }
                            _ => None,
                        };
                        session.complete(outcome, window, cx);
                        if let Some(message) = notice {
                            window.open_alert_dialog(cx, move |dialog, _, _| {
                                dialog
                                    .title(Msg::Backup.text())
                                    .description(message.clone())
                                    .ok_text(Msg::Close.text())
                                    .centered()
                            });
                        }
                    }
                    Err(error) => {
                        session.error.set(Some(match error.message_key.as_str() {
                            "errors.saveCli.commandNotFound" => Msg::Missing.text(),
                            "errors.saveCli.createDir" => Msg::CreateDir.text(),
                            "errors.saveCli.readFile" => Msg::ReadFile.text(),
                            "errors.saveCli.restrictedEnv" => Msg::Restricted.text(),
                            _ => Msg::SaveFailed.text(),
                        }));
                        session.busy.set(false);
                        window.refresh();
                    }
                });
            })
            .detach();
    }

    pub(super) fn footer(self: &Rc<Self>, action: Button, cx: &App) -> Div {
        let cancel = self.clone();
        v_flex()
            .gap_2()
            .children(self.error.get().map(|message| warning(message, cx)))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel")
                            .outline()
                            .label(Msg::Cancel.text())
                            .disabled(self.busy())
                            .on_click(move |_, w, c| cancel.cancel(w, c)),
                    )
                    .child(action.loading(self.busy.get()).disabled(self.busy())),
            )
    }
}

fn warning(message: &'static str, cx: &App) -> Div {
    div().text_sm().text_color(cx.theme().danger).child(message)
}

struct Row {
    key: Entity<InputState>,
    value: Entity<InputState>,
}

fn input(
    value: String,
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .default_value(value)
            .placeholder(placeholder)
    })
}

impl Row {
    fn new(entry: EnvRow, window: &mut Window, cx: &mut App) -> Self {
        Self {
            key: input(entry.key, Msg::Key.text(), window, cx),
            value: input(entry.value, Msg::Value.text(), window, cx),
        }
    }
}

struct Form {
    draft: CommandDraft,
    name: Entity<InputState>,
    command: Entity<TextareaState>,
    rows: Vec<Row>,
    validated: bool,
}

impl Form {
    fn snapshot(&self, cx: &App) -> CommandDraft {
        let mut draft = self.draft.clone();
        draft.name = self.name.read(cx).value().to_string();
        draft.command = self.command.read(cx).value().to_string();
        draft.envs = self
            .rows
            .iter()
            .map(|row| EnvRow {
                key: row.key.read(cx).value().to_string(),
                value: row.value.read(cx).value().to_string(),
            })
            .collect();
        draft
    }

    fn save(&mut self, editing: bool, session: &Rc<Session>, window: &mut Window, cx: &mut App) {
        if session.busy() {
            return;
        }
        self.validated = true;
        session.error.set(None);
        match self.snapshot(cx).to_command() {
            Ok(command) => session.submit(
                if editing {
                    Mutation::Update(command)
                } else {
                    Mutation::Create(command)
                },
                window,
                cx,
            ),
            Err(error) => {
                let focus = match error {
                    FormError::NameRequired => self.name.focus_handle(cx),
                    FormError::CommandRequired => self.command.focus_handle(cx),
                    FormError::InvalidKey { row } | FormError::RestrictedKey { row } => {
                        self.rows[row - 1].key.focus_handle(cx)
                    }
                    FormError::MissingId => {
                        session.error.set(Some(Msg::MissingId.text()));
                        self.name.focus_handle(cx)
                    }
                };
                focus.focus(window, cx);
                window.refresh();
            }
        }
    }

    fn body(&self, form: Entity<Self>, busy: bool, cx: &App) -> Div {
        let errors = if self.validated {
            self.snapshot(cx).errors()
        } else {
            Vec::new()
        };
        let toggle = form.clone();
        let mut fields = v_flex()
            .gap_3()
            .text_sm()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .child(Msg::Name.text()),
                    )
                    .child(Input::new(&self.name).disabled(busy))
                    .children(
                        errors
                            .contains(&FormError::NameRequired)
                            .then(|| warning(Msg::NameRequired.text(), cx)),
                    ),
            )
            .child(
                v_flex()
                    .gap_1()
                    // Textarea normally consumes Tab to indent. Keep the form's tab order.
                    .capture_action(|_: &IndentInline, w, c| {
                        c.stop_propagation();
                        w.focus_next(c);
                    })
                    .capture_action(|_: &OutdentInline, w, c| {
                        c.stop_propagation();
                        w.focus_prev(c);
                    })
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .child(Msg::Command.text()),
                    )
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(
                                Textarea::new(&self.command)
                                    .aria_label(Msg::Command.text())
                                    .disabled(busy),
                            ),
                    )
                    .children(
                        errors
                            .contains(&FormError::CommandRequired)
                            .then(|| warning(Msg::CommandRequired.text(), cx)),
                    ),
            )
            .child(
                Checkbox::new("root")
                    .label(Msg::Root.text())
                    .checked(self.draft.requires_root)
                    .disabled(busy)
                    .on_click(move |checked, w, c| {
                        toggle.update(c, |state, _| state.draft.requires_root = *checked);
                        w.refresh();
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .child(Msg::Env.text()),
            );
        if !self.rows.is_empty() {
            fields = fields.child(
                h_flex()
                    .gap_2()
                    .text_size(px(11.5))
                    .text_color(cx.theme().muted_foreground)
                    .child(div().flex_1().child(Msg::Key.text()))
                    .child(div().flex_1().child(Msg::Value.text()))
                    .child(div().w(px(28.))),
            );
        }
        for (index, entry) in self.rows.iter().enumerate() {
            let row = index + 1;
            let remove = form.clone();
            let key = entry.key.clone();
            let message = if errors.contains(&FormError::InvalidKey { row }) {
                Some(Msg::InvalidKey.text())
            } else if errors.contains(&FormError::RestrictedKey { row }) {
                Some(Msg::Restricted.text())
            } else {
                None
            };
            fields = fields.child(
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&entry.key)
                                        .aria_label(format!("{} {row}", Msg::Key.text()))
                                        .disabled(busy),
                                ),
                            )
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&entry.value)
                                        .aria_label(format!("{} {row}", Msg::Value.text()))
                                        .disabled(busy),
                                ),
                            )
                            .child(
                                Button::new(("remove", key.entity_id()))
                                    .small()
                                    .ghost()
                                    .icon(Icon::new(IconName::X))
                                    .accessibility_label(format!(
                                        "{} {row}",
                                        Msg::RemoveVariable.text()
                                    ))
                                    .tooltip(format!("{} {row}", Msg::RemoveVariable.text()))
                                    .disabled(busy)
                                    .on_click(move |_, w, c| {
                                        remove.update(c, |state, c| {
                                            state.rows.retain(|item| item.key != key);
                                            if let Some(next) =
                                                state.rows.get(index).or_else(|| state.rows.last())
                                            {
                                                next.key.focus_handle(c).focus(w, c);
                                            } else {
                                                state.command.focus_handle(c).focus(w, c);
                                            }
                                        });
                                        w.refresh();
                                    }),
                            ),
                    )
                    .children(message.map(|msg| warning(msg, cx))),
            );
        }
        fields.child(
            h_flex().child(
                Button::new("add-env")
                    .outline()
                    .label(Msg::AddVariable.text())
                    .disabled(busy)
                    .on_click(move |_, w, c| {
                        let entry = Row::new(EnvRow::default(), w, c);
                        entry.key.focus_handle(c).focus(w, c);
                        form.update(c, |state, _| state.rows.push(entry));
                        w.refresh();
                    }),
            ),
        )
    }
}

/// Start a new local draft. Its ID stays stable across failed submissions.
pub fn open_create(
    store: Store,
    window: &mut Window,
    cx: &mut App,
    callback: impl FnOnce(CommandOutcome, &mut Window, &mut App) + 'static,
) {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let draft = CommandDraft::create(format!("gpui-{}-{stamp}", std::process::id()));
    open(store, draft, false, window, cx, Box::new(callback));
}

pub fn open_edit(
    store: Store,
    command: &CliCommand,
    window: &mut Window,
    cx: &mut App,
    callback: impl FnOnce(CommandOutcome, &mut Window, &mut App) + 'static,
) {
    open(
        store,
        CommandDraft::edit(command),
        true,
        window,
        cx,
        Box::new(callback),
    );
}

fn open(
    store: Store,
    mut draft: CommandDraft,
    editing: bool,
    window: &mut Window,
    cx: &mut App,
    callback: Callback,
) {
    let session = Session::new(store, callback);
    let name = input(
        std::mem::take(&mut draft.name),
        Msg::Name.text(),
        window,
        cx,
    );
    let command = cx.new(|cx| {
        TextareaState::new(window, cx)
            .rows(3)
            .default_value(std::mem::take(&mut draft.command))
            .placeholder(Msg::Placeholder.text())
    });
    let rows = std::mem::take(&mut draft.envs)
        .into_iter()
        .map(|entry| Row::new(entry, window, cx))
        .collect();
    let form = cx.new(|_| Form {
        draft,
        name,
        command,
        rows,
        validated: false,
    });
    let state = session.clone();
    let id = window.open_dialog(cx, move |dialog, _, cx| {
        let cancel = state.clone();
        let save = state.clone();
        let target = form.clone();
        let body = form.read(cx).body(form.clone(), state.busy(), cx);
        dialog
            .title(if editing {
                Msg::Update.text()
            } else {
                Msg::Create.text()
            })
            .centered()
            .w(px(520.))
            .overlay_closable(false)
            .close_button(false)
            .keyboard(!state.busy())
            .on_cancel(move |_, w, c| {
                cancel.cancel(w, c);
                false
            })
            .on_ok(|_, _, _| false)
            .child(body)
            .footer(
                state.footer(
                    Button::new("save")
                        .primary()
                        .label(Msg::Save.text())
                        .on_click(move |_, w, c| {
                            target.update(c, |s, c| s.save(editing, &save, w, c))
                        }),
                    cx,
                ),
            )
    });
    session.dialog.set(Some(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reports_all_invalid_fields_together() {
        let mut draft = CommandDraft::create("test");
        draft.envs = vec![
            EnvRow {
                key: "9BAD".into(),
                value: String::new(),
            },
            EnvRow {
                key: " SHELL ".into(),
                value: "ignored".into(),
            },
        ];
        assert_eq!(
            draft.errors(),
            vec![
                FormError::NameRequired,
                FormError::CommandRequired,
                FormError::InvalidKey { row: 1 },
                FormError::RestrictedKey { row: 2 }
            ]
        );
    }

    #[test]
    fn corruption_after_load_ends_the_dialog_instead_of_allowing_retry() {
        let path = std::env::temp_dir().join(format!("clidb-301-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let store = Store::new(&path);
        let mut draft = CommandDraft::create("sample");
        draft.name = "Kiểm tra".into();
        draft.command = "true".into();
        store.create(draft.to_command().unwrap()).unwrap();
        let loaded = store.snapshot().unwrap().pop().unwrap();
        fs::write(path.join("clidb/data.json"), "invalid").unwrap();
        let outcome = Mutation::Update(loaded).apply(&store);
        let backup = path.join("clidb/data.corrupt.json");
        assert_eq!(fs::read_to_string(&backup).unwrap(), "invalid");
        fs::remove_dir_all(path).unwrap();
        assert!(
            matches!(outcome, Ok(CommandOutcome::Recovered { backup: saved, snapshot: Ok(commands) }) if saved == backup && commands.is_empty())
        );
    }

    #[test]
    fn write_failure_keeps_draft_for_retry_then_reopens_edits_and_deletes() {
        let path = std::env::temp_dir().join(format!("clidb-306-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let store = Store::new(&path);
        let mut draft = CommandDraft::create("sample");
        draft.name = "Kiểm tra".into();
        draft.command = "echo a\necho b".into();
        draft.requires_root = true;
        draft.envs.push(EnvRow {
            key: "MODE".into(),
            value: "a=b".into(),
        });

        let blocked = path.join("clidb");
        fs::write(&blocked, []).unwrap();
        assert!(
            Mutation::Create(draft.to_command().unwrap())
                .apply(&store)
                .is_err()
        );
        fs::remove_file(blocked).unwrap();
        let CommandOutcome::Saved(saved) = Mutation::Create(draft.to_command().unwrap())
            .apply(&store)
            .unwrap()
        else {
            panic!("missing save outcome")
        };
        let reopened = Store::new(&path).get("sample").unwrap();
        assert!(saved == reopened && reopened == draft.to_command().unwrap());

        let mut edit = CommandDraft::edit(&reopened);
        edit.name = "Đã sửa".into();
        edit.envs.clear();
        edit.requires_root = false;
        assert!(
            matches!(Mutation::Update(edit.to_command().unwrap()).apply(&store),Ok(CommandOutcome::Saved(command)) if command.id=="sample")
        );
        assert!(Store::new(&path).snapshot().unwrap() == [edit.to_command().unwrap()]);
        assert!(
            matches!(Mutation::Delete("sample".into()).apply(&store),Ok(CommandOutcome::Deleted(id)) if id=="sample")
        );
        assert!(Store::new(&path).snapshot().unwrap().is_empty());
        assert!(Mutation::Update(reopened).apply(&store).is_err());
        fs::remove_dir_all(path).unwrap();
    }
}
