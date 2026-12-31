# Sprint 2 handoff

Read [ownership](agent-ownership.md), [architecture](architecture.md) and
[GPUI conventions](gpui-conventions.md). The two preparation tasks are
parts of slices 08 and 09. They can start from the Sprint 1 baseline.

## Codex 1 — gpui/core

Start with **clidb#321**, then **clidb#322**. Use pure Rust unit tests in
the desktop library. Cargo discovers `crates/desktop/src/lib.rs` automatically.
Expose modules from there. Do not edit main.rs for these tasks.

- **#321** Create `command_form.rs`. Model a draft for create/edit, preserving
  ID, root flag and editable env rows. Convert validated drafts to CliCommand.
  Check validation and cancel behavior against `src/component/CommandFormModal.tsx`
  and `src/app/useCommandsCrud.ts`. Test duplicate and protected keys.
- **#322** Create `execution.rs`. Track state by command ID with start,
  startup failure, CommandEvent ingestion and timed flush. Match
  `src/app/useCommandExecutionStream.ts` for the 80 ms batching interval and
  1,000-line cap. Test interleaved commands, final flush, modal close,
  exit status and rerun using synthetic events and controlled time.

Post the proposed public API on each task for the lead. Leave **#306**
(form UI) and **#307** (output UI) for integration after their dependencies
clear and the lead shares the #305 branch state. Report blockers in Kanzo.

## Lead — gpui/ui

Implement **#303** theme, **#304** window and **#305** list in dependency
order. Share the selection and action API on #305. Review the two state
modules before connecting the views. Check CRUD, process output and the
Tauri build with isolated fixtures after integration.
