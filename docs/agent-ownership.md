# Parallel development

| Owner | Worktree | Branch | Kanzo tag | GitNexus repo |
| --- | --- | --- | --- | --- |
| Lead | clidb | gpui/ui | agent-ui | clidb |
| Codex 1 | clidb-core | gpui/core | agent-core | clidb-core |

Both worktrees use Kanzo project `clidb`. Check `git branch --show-current`
and `git status --short` before starting. Each checkout has its own target
directory and GitNexus index. Run GitNexus CLI commands with `--repo .` in
the task worktree. For MCP use the repo in the table.

The lead owns main.rs, window, theme, list, workspace manifests, lockfiles,
shared contracts and integration. Codex 1 owns the desktop library entry
point, command_form and execution modules and their tests. Agree on any
shared-file change through the relevant Kanzo task before editing it.
Use the existing core API for the two preparation tasks.

1. Check the assigned Kanzo task and dependencies. Set Doing when starting.
2. Follow AGENTS.md for impact checks. Run the checks in
   [GPUI conventions](gpui-conventions.md) and GitNexus detect_changes with
   scope all before each commit. Resolve partial or truncated reports.
3. Commit one slice at a time. Record branch, SHA, API, tests, limitations
   and session resume command on Kanzo. Move to Review. Leave Done to the user.
4. The lead reviews and integrates approved changes on gpui/ui. Coordinate
   synchronization before starting UI integration. Keep work local unless
   the user asks to publish it.
