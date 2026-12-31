//! Keep this state in the shell, independent of the output modal's lifetime.
//! Deliver worker events in order on the UI thread.
use clidb_core::{CommandError, CommandEvent, CommandFinished, CommandLog};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const LIMIT: usize = 1000;
const INTERVAL: Duration = Duration::from_millis(80);

pub enum Status {
    Running,
    Finished(CommandFinished),
    StartupFailed(CommandError),
}

pub struct Run {
    status: Status,
    lines: VecDeque<CommandLog>,
    pending: VecDeque<CommandLog>,
}

impl Run {
    pub fn status(&self) -> &Status {
        &self.status
    }
    pub fn lines(&self) -> &VecDeque<CommandLog> {
        &self.lines
    }

    fn flush(&mut self) {
        let excess = (self.lines.len() + self.pending.len()).saturating_sub(LIMIT);
        self.lines.drain(..excess);
        self.lines.append(&mut self.pending);
    }
}

#[derive(Default)]
pub struct ExecutionState {
    runs: HashMap<String, Run>,
    deadline: Option<Instant>,
}

impl ExecutionState {
    /// Invalidate results after a stored command changes, preserving live workers.
    pub fn forget_finished(&mut self, id: &str) {
        if self.running(id).is_none() {
            self.runs.remove(id);
        }
    }

    pub fn get(&self, id: &str) -> Option<&Run> {
        self.runs.get(id)
    }

    /// Spawn only when this returns true. Reopening a running command keeps its logs.
    pub fn start(&mut self, id: &str) -> bool {
        if self.running(id).is_some() {
            return false;
        }
        self.runs.insert(
            id.to_owned(),
            Run {
                status: Status::Running,
                lines: VecDeque::new(),
                pending: VecDeque::new(),
            },
        );
        true
    }

    fn running(&mut self, id: &str) -> Option<&mut Run> {
        self.runs
            .get_mut(id)
            .filter(|run| matches!(run.status, Status::Running))
    }

    pub fn startup_failed(&mut self, id: &str, error: CommandError) {
        if let Some(run) = self.running(id) {
            run.status = Status::StartupFailed(error);
            self.finish_batch(id);
        }
    }

    /// Returns true for an immediate visible change. Buffered logs share one timer.
    pub fn ingest(&mut self, event: CommandEvent, now: Instant) -> bool {
        match event {
            CommandEvent::Log(line) => {
                let Some(run) = self.running(&line.id) else {
                    return false;
                };
                if run.pending.len() == LIMIT {
                    run.pending.pop_front();
                }
                run.pending.push_back(line);
                self.deadline.get_or_insert(now + INTERVAL);
                false
            }
            CommandEvent::Finished(result) => {
                let Some(run) = self.running(&result.id) else {
                    return false;
                };
                let id = result.id.clone();
                run.status = Status::Finished(result);
                self.finish_batch(&id);
                true
            }
        }
    }

    fn finish_batch(&mut self, id: &str) {
        if let Some(run) = self.runs.get_mut(id) {
            run.flush();
        }
        if !self.runs.values().any(|run| !run.pending.is_empty()) {
            self.deadline = None;
        }
    }

    pub fn next_flush(&self) -> Option<Instant> {
        self.deadline
    }

    /// Call from the shell timer. Early or obsolete callbacks are harmless.
    pub fn flush_due(&mut self, now: Instant) -> bool {
        if self.deadline.is_none_or(|due| now < due) {
            return false;
        }
        self.deadline = None;
        for run in self.runs.values_mut().filter(|run| !run.pending.is_empty()) {
            run.flush();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(id: &str, stream: &'static str, text: &str) -> CommandEvent {
        CommandEvent::Log(CommandLog {
            id: id.into(),
            stream,
            text: text.into(),
        })
    }
    fn done(id: &str, exit_code: Option<i32>) -> CommandEvent {
        CommandEvent::Finished(CommandFinished {
            id: id.into(),
            success: exit_code == Some(0),
            exit_code,
        })
    }

    #[test]
    fn shared_timer_keeps_commands_and_streams_separate() {
        let now = Instant::now();
        let mut state = ExecutionState::default();
        assert!(state.start("a"));
        assert!(state.start("b"));
        assert!(!state.ingest(log("a", "stdout", "one"), now));
        let before = now + Duration::from_millis(79);
        state.ingest(log("b", "stderr", "other"), before);
        state.ingest(log("a", "stderr", "two"), before);
        assert!(!state.flush_due(before));
        assert!(state.get("a").unwrap().lines().is_empty());
        let due = now + Duration::from_millis(80);
        assert_eq!(state.next_flush(), Some(due));
        assert!(state.flush_due(due));
        let lines = state.get("a").unwrap().lines();
        assert_eq!((lines[0].stream, lines[0].text.as_str()), ("stdout", "one"));
        assert_eq!((lines[1].stream, lines[1].text.as_str()), ("stderr", "two"));
        assert_eq!(state.get("b").unwrap().lines()[0].text, "other");
        assert!(!state.flush_due(due));
    }

    #[test]
    fn closing_view_does_not_stop_run_or_delay_final_output() {
        let now = Instant::now();
        let mut state = ExecutionState::default();
        state.start("a");
        state.start("b");
        state.ingest(log("b", "stdout", "pending"), now);
        // The modal only borrows the run while open.
        {
            let view = state.get("a").unwrap();
            assert!(matches!(view.status(), Status::Running));
        }
        state.ingest(log("a", "stderr", "last"), now);
        assert!(!state.start("a"));
        assert!(state.ingest(done("a", Some(7)), now));
        assert!(!state.ingest(log("a", "stdout", "late"), now));
        let run = state.get("a").unwrap();
        assert_eq!(run.lines()[0].text, "last");
        assert!(matches!(run.status(),Status::Finished(f) if !f.success && f.exit_code==Some(7)));
        assert!(state.get("b").unwrap().lines().is_empty());
        assert!(state.flush_due(now + INTERVAL));
        assert_eq!(state.get("b").unwrap().lines().len(), 1);
        assert!(state.start("a"));
        assert!(state.get("a").unwrap().lines().is_empty());
        state.ingest(done("a", Some(0)), now + INTERVAL);
        assert!(
            matches!(state.get("a").unwrap().status(),Status::Finished(f) if f.success && f.exit_code==Some(0))
        );
    }

    #[test]
    fn bounds_pending_and_visible_history_across_batches() {
        let now = Instant::now();
        let mut state = ExecutionState::default();
        state.start("a");
        for i in 0..1100 {
            state.ingest(log("a", "stdout", &i.to_string()), now);
        }
        assert_eq!(state.get("a").unwrap().pending.len(), 1000);
        state.flush_due(now + INTERVAL);
        state.ingest(log("a", "stderr", "end"), now + INTERVAL);
        state.ingest(done("a", None), now + INTERVAL);
        let run = state.get("a").unwrap();
        assert_eq!(run.lines().len(), 1000);
        assert_eq!(run.lines()[0].text, "101");
        assert_eq!(run.lines()[999].text, "end");
        assert!(matches!(run.status(),Status::Finished(f) if f.exit_code.is_none()));
        assert_eq!(state.next_flush(), None);
    }

    #[test]
    fn startup_failure_allows_retry() {
        let mut state = ExecutionState::default();
        state.start("a");
        state.startup_failed("a", CommandError::new("spawn", None));
        assert!(
            matches!(state.get("a").unwrap().status(),Status::StartupFailed(e) if e.message_key=="spawn")
        );
        assert!(state.start("a"));
        assert!(matches!(state.get("a").unwrap().status(), Status::Running));
    }
}
