use clidb_core::{CliCommand, CommandError, Store};
use clidb_gpui::i18n::Msg;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    Styled as _, Window,
    assets::IconName,
    component::{ActiveTheme as _, Icon, h_flex},
    div, px,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DropPosition {
    Before,
    After,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DropTarget {
    pub(super) target_id: String,
    pub(super) position: DropPosition,
}

#[derive(Clone)]
pub(super) struct DragCommand {
    pub(super) id: String,
    pub(super) name: String,
}

pub(super) struct DragCommandPreview {
    name: String,
}

impl Render for DragCommandPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .cursor_grab()
            .px_3()
            .py_2()
            .gap_2()
            .max_w(px(280.))
            // GPUI draws drag previews outside Root, so set font and text size explicitly.
            .font_family(theme.font_family.clone())
            .text_sm()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.primary)
            .bg(theme.background)
            .text_color(theme.foreground)
            .shadow_md()
            .opacity(0.92)
            .child(
                Icon::new(IconName::GripVertical)
                    .size_4()
                    .text_color(theme.muted_foreground),
            )
            .child(
                div()
                    .truncate()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.name.clone()),
            )
    }
}

pub(super) fn preview(name: String, cx: &mut App) -> Entity<DragCommandPreview> {
    cx.new(|_| DragCommandPreview { name })
}

#[derive(Default)]
pub(super) struct ReorderState {
    dragging_id: Option<String>,
    drop_target: Option<DropTarget>,
    pub(super) saving: bool,
    pub(super) error: Option<Msg>,
    generation: u64,
}

impl ReorderState {
    pub(super) fn start_drag(&mut self, id: String) {
        self.dragging_id = Some(id);
        self.drop_target = None;
    }

    pub(super) fn clear_drag(&mut self) -> bool {
        let changed = self.dragging_id.is_some() || self.drop_target.is_some();
        self.dragging_id = None;
        self.drop_target = None;
        changed
    }

    pub(super) fn is_dragging(&self, id: &str) -> bool {
        self.dragging_id.as_deref() == Some(id)
    }

    pub(super) fn indicator_for(&self, id: &str) -> Option<DropPosition> {
        self.drop_target
            .as_ref()
            .filter(|target| target.target_id == id)
            .map(|target| target.position)
    }

    pub(super) fn update_target(
        &mut self,
        commands: &[CliCommand],
        dragged_id: &str,
        target_id: &str,
        position: DropPosition,
    ) -> bool {
        let next = plan_drop(commands, dragged_id, target_id, position).map(|_| DropTarget {
            target_id: target_id.into(),
            position,
        });
        if self.drop_target == next {
            return false;
        }
        self.drop_target = next;
        true
    }

    pub(super) fn leave_target(&mut self, target_id: &str) -> bool {
        if self
            .drop_target
            .as_ref()
            .is_some_and(|target| target.target_id == target_id)
        {
            self.drop_target = None;
            return true;
        }
        false
    }

    pub(super) fn begin_save(&mut self) -> u64 {
        self.generation += 1;
        self.saving = true;
        self.error = None;
        self.clear_drag();
        self.generation
    }

    pub(super) fn invalidate(&mut self) {
        self.generation += 1;
        self.saving = false;
        self.error = None;
        self.clear_drag();
    }

    pub(super) fn finish_save(&mut self, generation: u64, error: Option<Msg>) -> bool {
        if self.generation != generation {
            return false;
        }
        self.saving = false;
        self.error = error;
        true
    }

    pub(super) fn dismiss_error(&mut self) {
        self.error = None;
    }
}

pub(super) fn plan_drop(
    commands: &[CliCommand],
    dragged_id: &str,
    target_id: &str,
    position: DropPosition,
) -> Option<Vec<CliCommand>> {
    let from = commands.iter().position(|c| c.id == dragged_id)?;
    let target = commands.iter().position(|c| c.id == target_id)?;
    let raw_to = match position {
        DropPosition::Before => target,
        DropPosition::After => target + 1,
    };
    if raw_to == from || raw_to == from + 1 {
        return None;
    }
    let dest = if from < raw_to { raw_to - 1 } else { raw_to };
    let mut next = commands.to_vec();
    let moved = next.remove(from);
    next.insert(dest, moved);
    Some(next)
}

pub(super) fn plan_step(
    commands: &[CliCommand],
    id: &str,
    delta: isize,
) -> Option<Vec<CliCommand>> {
    let from = commands.iter().position(|c| c.id == id)?;
    let to = from.checked_add_signed(delta)?;
    if to >= commands.len() || to == from {
        return None;
    }
    let mut next = commands.to_vec();
    next.swap(from, to);
    Some(next)
}

#[derive(Debug)]
pub(super) enum PersistOutcome {
    Saved,
    Recovered {
        backup: PathBuf,
        snapshot: Result<Vec<CliCommand>, CommandError>,
    },
    Failed {
        message: Msg,
        snapshot: Option<Vec<CliCommand>>,
    },
}

pub(super) fn recovery_notice(backup: &Path) -> String {
    format!("{} {}", Msg::Recovered.text(), backup.display())
}

pub(super) fn persist_order(store: &Store, ordered_ids: &[String]) -> PersistOutcome {
    match store.reorder(ordered_ids) {
        Ok(()) => PersistOutcome::Saved,
        Err(CommandError {
            recovery_backup: Some(backup),
            ..
        }) => PersistOutcome::Recovered {
            backup,
            snapshot: store.snapshot(),
        },
        Err(err) => {
            let message = match err.message_key.as_str() {
                "errors.saveCli.createDir" => Msg::CreateDir,
                "errors.saveCli.readFile" => Msg::ReadFile,
                "errors.saveCli.deserialize" => Msg::ReadData,
                _ => Msg::Reorder,
            };
            PersistOutcome::Failed {
                message,
                snapshot: store.snapshot().ok(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("clidb-308-{label}-{}-{stamp}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn cmd(id: &str, name: &str, body: &str) -> CliCommand {
        CliCommand {
            id: id.into(),
            name: name.into(),
            command: body.into(),
            requires_root: false,
            envs: Default::default(),
        }
    }

    fn ids(commands: &[CliCommand]) -> Vec<&str> {
        commands.iter().map(|c| c.id.as_str()).collect()
    }

    fn id_strings(commands: &[CliCommand]) -> Vec<String> {
        commands.iter().map(|c| c.id.clone()).collect()
    }

    #[test]
    fn first_to_last_and_last_to_first_persist_across_reopen() {
        let dir = temp_dir("persist");
        let store = Store::new(&dir);
        let initial = vec![
            cmd("id-a", "Đầu", "echo a"),
            cmd("id-b", "Giữa", "echo b"),
            cmd("id-c", "Cuối", "echo c"),
        ];
        for entry in &initial {
            store.create(entry.clone()).unwrap();
        }

        // Drag first after last: [a, b, c] -> [b, c, a]
        let moved_down = plan_drop(&initial, "id-a", "id-c", DropPosition::After).unwrap();
        assert_eq!(ids(&moved_down), vec!["id-b", "id-c", "id-a"]);
        assert!(matches!(
            persist_order(&store, &id_strings(&moved_down)),
            PersistOutcome::Saved
        ));
        let reopened = Store::new(&dir).snapshot().unwrap();
        assert_eq!(ids(&reopened), vec!["id-b", "id-c", "id-a"]);

        // Drag last before first: [b, c, a] -> [a, b, c]
        let moved_up = plan_drop(&reopened, "id-a", "id-b", DropPosition::Before).unwrap();
        assert_eq!(ids(&moved_up), vec!["id-a", "id-b", "id-c"]);
        assert!(matches!(
            persist_order(&store, &id_strings(&moved_up)),
            PersistOutcome::Saved
        ));
        let reopened_again = Store::new(&dir).snapshot().unwrap();
        assert_eq!(ids(&reopened_again), vec!["id-a", "id-b", "id-c"]);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cancel_and_noop_drops_leave_order_and_store_unchanged() {
        let commands = vec![
            cmd("id-a", "A", "echo a"),
            cmd("id-b", "B", "echo b"),
            cmd("id-c", "C", "echo c"),
        ];
        let mut state = ReorderState::default();
        state.start_drag("id-a".into());
        assert!(state.is_dragging("id-a"));
        assert!(!state.update_target(&commands, "id-a", "id-a", DropPosition::Before));
        assert!(!state.update_target(&commands, "id-a", "id-a", DropPosition::After));
        assert!(!state.update_target(&commands, "id-a", "id-b", DropPosition::Before));
        assert!(state.update_target(&commands, "id-a", "id-b", DropPosition::After));
        assert_eq!(state.indicator_for("id-b"), Some(DropPosition::After));
        assert!(state.clear_drag());
        assert!(!state.is_dragging("id-a"));
        assert_eq!(state.indicator_for("id-b"), None);
        assert!(!state.clear_drag());

        assert!(plan_drop(&commands, "id-b", "id-a", DropPosition::After).is_none());
        assert!(plan_drop(&commands, "missing", "id-a", DropPosition::Before).is_none());
        assert!(plan_drop(&commands, "id-a", "missing", DropPosition::After).is_none());
        assert!(plan_step(&commands, "id-a", -1).is_none());
        assert!(plan_step(&commands, "id-c", 1).is_none());
        assert_eq!(
            ids(&plan_step(&commands, "id-a", 1).unwrap()),
            vec!["id-b", "id-a", "id-c"]
        );
    }

    #[test]
    fn write_failure_maps_error_and_rolls_back_without_losing_ids() {
        let dir = temp_dir("write-fail");
        let store = Store::new(&dir);
        let initial = vec![
            cmd("id-1", "Một", "echo 1"),
            cmd("id-2", "Hai", "echo 2"),
            cmd("id-3", "Ba", "echo 3"),
        ];
        for entry in &initial {
            store.create(entry.clone()).unwrap();
        }
        let proposed = plan_drop(&initial, "id-3", "id-1", DropPosition::Before).unwrap();

        // Case 1: clidb dir is read-only so write fails while snapshot can still read disk truth.
        #[cfg(unix)]
        {
            let data_dir = dir.join("clidb");
            let original_mode = fs::metadata(&data_dir).unwrap().permissions().mode();
            let mut ro = fs::metadata(&data_dir).unwrap().permissions();
            ro.set_mode(0o500);
            fs::set_permissions(&data_dir, ro).unwrap();

            let PersistOutcome::Failed { message, snapshot } =
                persist_order(&store, &id_strings(&proposed))
            else {
                panic!("expected persist failure for read-only directory");
            };
            assert!(matches!(message, Msg::Reorder));
            let rolled_back = snapshot.unwrap_or_else(|| initial.clone());
            assert_eq!(ids(&rolled_back), vec!["id-1", "id-2", "id-3"]);

            let mut rw = fs::metadata(&data_dir).unwrap().permissions();
            rw.set_mode(original_mode);
            fs::set_permissions(&data_dir, rw).unwrap();
        }

        // Case 2: clidb path is replaced by a regular file so both reorder and snapshot fail.
        let blocked_dir = temp_dir("blocked");
        fs::write(blocked_dir.join("clidb"), b"not a directory").unwrap();
        let blocked_store = Store::new(&blocked_dir);
        let PersistOutcome::Failed { message, snapshot } =
            persist_order(&blocked_store, &id_strings(&proposed))
        else {
            panic!("expected persist failure when clidb is not a directory");
        };
        assert!(matches!(message, Msg::ReadFile));
        assert!(snapshot.is_none());

        // Stale save generation should be ignored after reload invalidation.
        let mut state = ReorderState::default();
        let gen1 = state.begin_save();
        assert!(state.saving);
        state.invalidate();
        assert!(!state.saving);
        assert!(!state.finish_save(gen1, Some(Msg::Reorder)));
        assert!(state.error.is_none());

        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&blocked_dir).unwrap();
    }

    #[test]
    fn duplicate_names_preserve_ids_and_selection_across_reorder() {
        let commands = vec![
            cmd("id-first", "Kiểm tra", "echo first"),
            cmd("id-second", "Kiểm tra", "echo second"),
        ];
        let reordered = plan_drop(&commands, "id-first", "id-second", DropPosition::After).unwrap();
        assert_eq!(ids(&reordered), vec!["id-second", "id-first"]);
        assert_eq!(
            reordered
                .iter()
                .find(|c| c.id == "id-first")
                .unwrap()
                .command,
            "echo first"
        );
        assert_eq!(
            reordered
                .iter()
                .find(|c| c.id == "id-second")
                .unwrap()
                .command,
            "echo second"
        );
    }

    #[test]
    fn corrupt_data_json_reports_recovery_backup_and_resets_store() {
        let dir = temp_dir("corrupt");
        let store = Store::new(&dir);
        store.create(cmd("id-1", "Một", "echo 1")).unwrap();
        store.create(cmd("id-2", "Hai", "echo 2")).unwrap();

        fs::write(dir.join("clidb/data.json"), "invalid").unwrap();
        let outcome = persist_order(&store, &["id-2".into(), "id-1".into()]);
        let expected_backup = dir.join("clidb/data.corrupt.json");

        match outcome {
            PersistOutcome::Recovered {
                backup,
                snapshot: Ok(commands),
            } => {
                assert_eq!(backup, expected_backup);
                assert_eq!(fs::read_to_string(&backup).unwrap(), "invalid");
                assert!(commands.is_empty());
                let (english, vietnamese) = crate::test_locale::with_lock(|| {
                    use gpui_kit::component::set_locale;
                    set_locale("en");
                    let en = recovery_notice(&backup);
                    set_locale("vi");
                    let vi = recovery_notice(&backup);
                    (en, vi)
                });
                assert!(english.contains("data.json was corrupt"));
                assert!(vietnamese.contains("data.json bị lỗi"));
                for notice in [english, vietnamese] {
                    assert!(notice.ends_with(&backup.display().to_string()));
                }
            }
            other => panic!("expected recovery outcome, got {other:?}"),
        }

        assert!(Store::new(&dir).snapshot().unwrap().is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }
}
