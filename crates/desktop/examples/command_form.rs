//! Isolated UI smoke test. Run with --features gpui-kit/driver to drive via stdin.
use clidb_core::{CliCommand, Store};
use clidb_gpui::{
    command_delete_dialog::open_delete,
    command_form_view::{CommandOutcome, open_create, open_edit},
};
use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
    WindowOptions,
    component::{button::Button, h_flex},
};
use std::path::PathBuf;

struct Fixture {
    path: PathBuf,
    command: Option<CliCommand>,
}

impl Render for Fixture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = h_flex().gap_2().p_4();
        for label in ["Create", "Edit", "Delete", "Fail"] {
            let page = cx.weak_entity();
            bar = bar.child(Button::new(label).label(label).on_click(cx.listener(
                move |this, _, window, cx| {
                    let saved_path = if label == "Fail" {
                        this.path.join("blocked")
                    } else {
                        this.path.clone()
                    };
                    let store = Store::new(&saved_path);
                    let page = page.clone();
                    let done = move |outcome, _: &mut Window, cx: &mut gpui_kit::App| {
                        let _ = page.update(cx, |this, cx| {
                            match outcome {
                                CommandOutcome::Saved(command) => {
                                    let saved = Store::new(&saved_path).get(&command.id).unwrap();
                                    assert!(saved == command);
                                    this.command = Some(saved);
                                    eprintln!("saved");
                                }
                                CommandOutcome::Deleted(id) => {
                                    assert!(Store::new(&this.path).get(&id).is_err());
                                    this.command = None;
                                    eprintln!("deleted");
                                }
                                CommandOutcome::Recovered { snapshot, .. } => {
                                    this.command = snapshot.unwrap().pop();
                                    eprintln!("recovered");
                                }
                                CommandOutcome::Cancelled => {
                                    let commands = Store::new(&this.path).snapshot().unwrap();
                                    assert!(commands.last() == this.command.as_ref());
                                    eprintln!("cancelled");
                                }
                            }
                            cx.notify();
                        });
                    };
                    match (label, &this.command) {
                        ("Create" | "Fail", _) => open_create(store, window, cx, done),
                        ("Edit", Some(command)) => open_edit(store, command, window, cx, done),
                        ("Delete", Some(command)) => open_delete(store, command, window, cx, done),
                        _ => {}
                    }
                },
            )));
        }
        bar
    }
}

fn main() {
    let path = std::env::temp_dir().join(format!("clidb-form-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    // A real write failure, isolated from the user's application directory.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = path.join("blocked/clidb");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    }
    #[cfg(not(unix))]
    std::fs::write(path.join("blocked"), []).unwrap();
    let fixture = Fixture {
        path: path.clone(),
        command: None,
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                window.set_window_title("CLIDB-306-fixture");
                cx.new(|_| fixture)
            })
            .detach();
        });
    std::fs::remove_dir_all(path).unwrap();
}
