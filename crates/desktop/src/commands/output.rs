use super::*;
use clidb_core::{CommandError, CommandEvent, execute};
use clidb_gpui::execution::{ExecutionState, Status};
use clidb_gpui::i18n::Msg;
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};

enum Message {
    Event(CommandEvent),
    Failed(String, CommandError),
}

pub(super) struct Output {
    state: ExecutionState,
    pub(super) active: Option<(String, String)>,
    scroll: UniformListScrollHandle,
    tx: SyncSender<Message>,
    rx: Receiver<Message>,
    running: usize,
}

impl Default for Output {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel(4096);
        Self {
            state: ExecutionState::default(),
            active: None,
            scroll: UniformListScrollHandle::new(),
            tx,
            rx,
            running: 0,
        }
    }
}

impl Output {
    pub(super) fn forget(&mut self, id: &str) {
        self.state.forget_finished(id);
        if self.active.as_ref().is_some_and(|(key, _)| key == id) && self.state.get(id).is_none() {
            self.active = None;
        }
    }

    pub(super) fn status(&self, id: &str) -> Option<&Status> {
        self.state.get(id).map(|r| r.status())
    }

    pub(super) fn open(&mut self, cmd: &CliCommand, launch: bool, cx: &mut Context<CommandPage>) {
        self.active = Some((cmd.id.clone(), cmd.name.clone()));
        self.scroll = UniformListScrollHandle::new();
        self.scroll.scroll_to_bottom();
        cx.notify();
        if !launch || !self.state.start(&cmd.id) {
            return;
        }
        let tx = self.tx.clone();
        let command = cmd.clone();
        cx.background_executor()
            .spawn(async move {
                launch_worker(command, tx);
            })
            .detach();
        self.running += 1;
        if self.running > 1 {
            return;
        }
        // One bounded drain for all runs. Never wait on a pipe on the UI thread.
        cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let keep = view.update(cx, |page, cx| {
                    if page.output.drain(Instant::now()) {
                        cx.notify();
                    }
                    page.output.running > 0
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn drain(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for message in self.rx.try_iter().take(4096) {
            match message {
                Message::Event(event) => {
                    if matches!(event, CommandEvent::Finished(_)) {
                        self.running -= 1;
                    }
                    changed |= self.state.ingest(event, now);
                }
                Message::Failed(id, error) => {
                    self.running -= 1;
                    self.state.startup_failed(&id, error);
                    changed = true;
                }
            }
        }
        changed |= self.state.flush_due(now);
        if changed && self.scroll.is_scrolled_to_end() != Some(false) {
            self.scroll.scroll_to_bottom();
        }
        changed
    }

    pub(super) fn panel(&self, cx: &Context<CommandPage>) -> Option<Div> {
        let (id, name) = self.active.as_ref()?;
        let run = self.state.get(id)?;
        let t = cx.theme();
        let (icon, label, color) = match run.status() {
            Status::Running => (
                IconName::LoaderCircle,
                Msg::Running.text().into(),
                t.success,
            ),
            Status::StartupFailed(_) => {
                (IconName::CircleAlert, Msg::Failed.text().into(), t.danger)
            }
            Status::Finished(f) => {
                let text = f.exit_code.map_or_else(
                    || Msg::Stopped.text().into(),
                    |code| format!("{} {code}", Msg::ExitCode.text()),
                );
                if f.success {
                    (IconName::CircleCheck, text, t.success)
                } else {
                    (IconName::CircleX, text, t.danger)
                }
            }
        };
        let empty = run.lines().is_empty();
        let heading = h_flex()
            .flex_shrink_0()
            .px_5()
            .py_2()
            .gap_2()
            .border_b_1()
            .border_color(t.border)
            .child(
                Icon::new(IconName::Terminal)
                    .size_4()
                    .flex_shrink_0()
                    .text_color(t.muted_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(name.clone()),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .px_1p5()
                    .py_0p5()
                    .rounded_sm()
                    .bg(color.opacity(0.10))
                    .text_color(color)
                    .text_xs()
                    .child(Icon::new(icon).size_3())
                    .child(label),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        theme::icon_button("copy-output", IconName::Copy, Msg::CopyOutput.text())
                            .disabled(empty)
                            .on_click(cx.listener(|page, _, _, cx| {
                                if let Some((id, _)) = &page.output.active
                                    && let Some(run) = page.output.state.get(id)
                                {
                                    let text = run
                                        .lines()
                                        .iter()
                                        .map(|l| l.text.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                                }
                            })),
                    )
                    .child(
                        theme::icon_button("close-output", IconName::X, Msg::CloseOutput.text())
                            .on_click(cx.listener(|page, _, _, cx| {
                                page.output.active = None;
                                cx.notify();
                            })),
                    ),
            );
        let body = if empty {
            let hint = match run.status() {
                Status::StartupFailed(err) => err
                    .detail
                    .clone()
                    .unwrap_or_else(|| Msg::LaunchError.text().into()),
                Status::Running => Msg::Waiting.text().into(),
                Status::Finished(_) => Msg::NoOutput.text().into(),
            };
            shell::content().bg(theme::output_surface(cx)).child(
                theme::code(cx)
                    .px_4()
                    .py_3()
                    .text_color(theme::output_muted())
                    .child(hint),
            )
        } else {
            let page = cx.weak_entity();
            let key = id.clone();
            let lines = uniform_list(
                format!("output-{id}"),
                run.lines().len(),
                move |range, _, cx| {
                    let Some(view) = page.upgrade() else {
                        return Vec::new();
                    };
                    let Some(run) = view.read(cx).output.state.get(&key) else {
                        return Vec::new();
                    };
                    range
                        .filter_map(|i| {
                            run.lines().get(i).map(|line| {
                                let color = if line.stream == "stderr" {
                                    theme::output_stderr()
                                } else {
                                    theme::output_foreground()
                                };
                                theme::code(cx)
                                    .flex()
                                    .h_5()
                                    .px_4()
                                    .text_size(px(12.))
                                    .line_height(px(20.))
                                    .text_color(color)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(line.text.clone()),
                                    )
                            })
                        })
                        .collect()
                },
            )
            .size_full()
            .track_scroll(&self.scroll);
            shell::content()
                .relative()
                .py_2()
                .bg(theme::output_surface(cx))
                .child(lines)
                .vertical_scrollbar(&self.scroll)
        };
        Some(
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .h(gpui_kit::relative(0.45))
                .border_t_1()
                .border_color(t.border)
                .bg(t.secondary)
                .child(heading)
                .child(body),
        )
    }
}

fn launch_worker(command: CliCommand, tx: SyncSender<Message>) {
    let events = tx.clone();
    if let Err(err) = execute(&command, move |event| {
        let _ = events.send(Message::Event(event));
    }) {
        let _ = tx.send(Message::Failed(command.id, err));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn start(output: &mut Output, id: &str, script: &str) {
        let cmd = CliCommand {
            id: id.into(),
            name: id.into(),
            command: script.into(),
            requires_root: false,
            envs: Default::default(),
        };
        assert!(output.state.start(id));
        output.running += 1;
        launch_worker(cmd, output.tx.clone());
    }

    fn finish(output: &mut Output) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while output.running > 0 {
            assert!(Instant::now() < deadline, "worker stalled");
            output.drain(Instant::now());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn parallel_pipes_keep_the_tail_and_the_final_error() {
        let mut output = Output::default();
        start(&mut output, "big", "seq 1 1300; printf tail");
        start(&mut output, "other", "printf problem >&2; exit 7");
        finish(&mut output);
        let lines = output.state.get("big").unwrap().lines();
        assert_eq!(lines.len(), 1000);
        assert_eq!(lines[0].text, "302");
        assert_eq!(lines[999].text, "tail");
        let other = output.state.get("other").unwrap();
        assert_eq!(other.lines().len(), 1);
        assert_eq!(other.lines()[0].stream, "stderr");
        assert_eq!(other.lines()[0].text, "problem");
        assert!(matches!(other.status(),Status::Finished(f) if f.exit_code==Some(7)));
    }

    #[test]
    fn spawn_error_releases_the_id_for_retry() {
        let mut output = Output::default();
        start(&mut output, "retry", "bad\0command");
        finish(&mut output);
        assert!(matches!(
            output.status("retry"),
            Some(Status::StartupFailed(_))
        ));
        start(&mut output, "retry", "true");
        finish(&mut output);
        assert!(matches!(output.status("retry"),Some(Status::Finished(f)) if f.success));
    }
}
