# GPUI conventions

Use the pinned GPUI Kit facade and the local gpui-kit and
gpui-kit-design-guides skills. Check APIs against the locked crate source.
Initialize the kit once and use its window helper to install Root.

- Use command IDs for row identity, form targets and execution state.
- Let the shell own selection and modal visibility. Keep drafts local.
- Render existing state. Perform storage and process work outside render.
- Use theme tokens, visible keyboard focus and the VI/EN translation keys.
- Model stdout and stderr separately in each line. Flush pending lines on
  completion. Closing an output view must preserve the running process.

Run these checks at the worktree root with the installed Rust toolchain.

```sh
cargo +1.101.0 fmt --all --check
cargo +1.101.0 test --workspace --locked
cargo +1.101.0 clippy --workspace --all-targets --locked -- -D warnings
```

For visible changes, also open the app with sample data and check keyboard
navigation, Vietnamese text, and window close. Record untested paths in Kanzo.
