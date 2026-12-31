//! Explicit confirmation before deleting a saved command.
use crate::command_form_view::{CommandOutcome, Mutation, Session};
use crate::i18n::Msg;
use clidb_core::{CliCommand, Store};
use gpui_kit::{
    App, Window,
    component::{
        WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
};

pub fn open_delete(
    store: Store,
    command: &CliCommand,
    window: &mut Window,
    cx: &mut App,
    callback: impl FnOnce(CommandOutcome, &mut Window, &mut App) + 'static,
) {
    let session = Session::new(store, Box::new(callback));
    let state = session.clone();
    let name = command.name.clone();
    let target = command.id.clone();
    let id = window.open_alert_dialog(cx, move |dialog, _, cx| {
        let cancel = state.clone();
        let delete = state.clone();
        let id = target.clone();
        dialog
            .title(Msg::Confirm.text())
            .centered()
            .description(format!("“{name}” {}", Msg::Permanent.text()))
            .close_button(false)
            .keyboard(!state.busy())
            .on_cancel(move |_, w, c| {
                cancel.cancel(w, c);
                false
            })
            .on_ok(|_, _, _| false)
            .footer(
                state.footer(
                    Button::new("delete")
                        .danger()
                        .label(Msg::Delete.text())
                        .on_click(move |_, w, c| delete.submit(Mutation::Delete(id.clone()), w, c)),
                    cx,
                ),
            )
    });
    session.dialog.set(Some(id));
}
