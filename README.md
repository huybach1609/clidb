# clidb

A desktop CLI command manager written in Rust with GPUI.

Linux only for now. Windows and macOS builds are planned; until then, use
[v0.1.4](https://github.com/huybach1609/clidb/releases/tag/v0.1.4), the last release with them.

---

## Installation

### Arch Linux and derivatives

Build the checkout you cloned (needs `rust`/`cargo` or `rustup`):

```bash
git clone https://github.com/huybach1609/clidb.git
cd clidb/packaging/clidb
makepkg -si
```

To update, `git pull` and run `makepkg -sif`. To remove, `sudo pacman -R clidb`.

### Other distributions

Download the AppImage, `.deb` or `.tar.gz` from
[GitHub Releases](https://github.com/huybach1609/clidb/releases) (from v0.2.0).

Commands are stored in `~/.local/share/vn.io.weback1609.clidb/clidb/data.json`,
the same file v0.1.x used.

---

## Development

The toolchain is pinned in `rust-toolchain.toml`. You need X11 or Wayland, a
working Vulkan driver, and on Arch `base-devel`, `pkgconf`, `libxkbcommon-x11`,
`fontconfig` and `openssl`.

```bash
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run -p clidb-gpui
```

Only one instance runs at a time. To try sample data, close the running app first:

```bash
(
  export XDG_DATA_HOME="$(mktemp -d)"
  db="$XDG_DATA_HOME/vn.io.weback1609.clidb/clidb"
  mkdir -p "$db"
  printf '%s\n' '[{"id":"demo","name":"Example","command":"true"}]' > "$db/data.json"
  cargo run -p clidb-gpui
)
```

Root commands use `pkexec` from polkit.

## Releasing

Set the version in `crates/*/Cargo.toml` and `packaging/clidb/PKGBUILD`, then push a
matching `v*` tag. CI builds the packages and creates the release. To build them
locally: `sh packaging/linux/build.sh tar deb`.

## License

MIT
