# CLIDB desktop architecture

The Cargo workspace builds the GPUI app and its core. Data lives under the
application directory `vn.io.weback1609.clidb`; Store appends `clidb/data.json`.

- `crates/core/src/lib.rs` owns CliCommand and serializable CommandError keys.
- `crates/core/src/storage.rs` owns CRUD, ordering and recovery. Use snapshot
  for read-only previews. list can repair malformed data.
- `crates/core/src/executor.rs` starts a process and sends CommandEvent values
  from worker threads. Startup errors return directly. Finished follows
  drainage of both pipes. Preserve each stream's order independently.
- `crates/desktop/src/main.rs` owns GPUI startup and window lifetime.

Sprint 2 adds a desktop library for form and execution state. The shell
consumes its public types through `clidb_gpui`. Keep form drafts separate
from persisted commands. Send execution events to the UI thread before
updating entities. Keep command bodies and environment values out of logs.

Use a temporary XDG_DATA_HOME for manual tests. See the [README](../README.md)
for setup and an isolated sample. Never run commands from a user's real DB
during testing.
