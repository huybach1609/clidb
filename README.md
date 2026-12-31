# clidb

A sleek desktop CLI command manager built with Tauri v2 and React.

---

## Installation

### Arch Linux / Arch-based distributions (CachyOS, Manjaro, EndeavourOS)

You can install `clidb` using `makepkg` without needing the AUR. Choose one of the two options below:

#### Option 1: Fast installation from pre-compiled binary (`clidb-bin`, Recommended)
Installs in seconds. No need to install `rust`, `cargo`, or `bun`.

```bash
git clone https://github.com/huybach1609/clidb.git
cd clidb/packaging/clidb-bin
makepkg -si
```

#### Option 2: Compile from source (`clidb`)
Builds and compiles the source code locally on your machine. Requires `rust`, `cargo`, and `bun` installed.

```bash
git clone https://github.com/huybach1609/clidb.git
cd clidb/packaging/clidb
makepkg -si
```

#### Updating
To update to a newer release in the future:

```bash
git pull
# Run makepkg -sif in your preferred directory (packaging/clidb-bin or packaging/clidb)
makepkg -sif
```

#### Uninstalling
Since both packages register with `pacman`, remove them anytime with:

```bash
sudo pacman -R clidb
```

---

### Other Linux Distributions

* **AppImage**: Download `clidb_<version>_amd64.AppImage` from [GitHub Releases](https://github.com/huybach1609/clidb/releases), make it executable (`chmod +x`), and run.
* **Debian / Ubuntu**: Download and install `clidb_<version>_amd64.deb` from [GitHub Releases](https://github.com/huybach1609/clidb/releases):
  ```bash
  sudo dpkg -i clidb_<version>_amd64.deb
  ```

---

### macOS & Windows

Pre-built installers are available on the [Releases page](https://github.com/huybach1609/clidb/releases):
* **macOS**: `.dmg` or `.app.tar.gz` (Apple Silicon `aarch64`)
* **Windows**: `.msi` or `setup.exe` (x64)

---

## Development

### GPUI preview on Linux

The Rust workspace contains `clidb-core` and `clidb-gpui`. The Tauri app
still builds separately in `src-tauri` and uses the same core. The GPUI
preview lists saved commands in storage order. Select a row to inspect its
command or use the menu to copy it. Reload to see changes from Tauri.
Use Play to execute a trusted command. Closing the output panel leaves the
process running. Reopen it from the row menu. The panel retains the last
1,000 lines and Copy includes the full text of visually truncated lines.
Use Add to create commands and the row menu to edit or delete them.
Editing and deletion are disabled while that command runs.

Use Rust 1.101.0 for GPUI Kit 1.2.0 and GPUI 0.3.0. Rust 1.97.1 fails
to compile the GPUI macros. These commands keep your default toolchain
unchanged. On Arch Linux, use a graphical session with X11 or XWayland,
a working Vulkan driver, and the development tools from `base-devel`,
`pkgconf`, `libxkbcommon-x11`, `fontconfig` and `openssl`.

```bash
rustup toolchain install 1.101.0 --profile minimal --component clippy,rustfmt
cargo +1.101.0 test --locked -p clidb-core
cargo +1.101.0 run --locked -p clidb-gpui
```

To try the preview with isolated sample data, run this from the repository root.

```bash
(
  export XDG_DATA_HOME="$(mktemp -d)"
  db="$XDG_DATA_HOME/vn.io.weback1609.clidb/clidb"
  mkdir -p "$db"
  printf '%s\n' '[{"id":"demo","name":"Example","command":"true"}]' > "$db/data.json"
  cargo +1.101.0 run --locked -p clidb-gpui
)
```

Expect one saved command. Closing the window should exit the process.
The preview leaves malformed data untouched. Tauri backs up malformed
JSON before resetting it. Linux elevation uses `pkexec` from polkit.
The automated denial test uses a local stub and never requests privileges.

For Codex, the optional `gpui-kit` and `gpui-kit-design-guides` skills
cover component APIs, window ownership, and design conventions.

### Tauri

#### Prerequisites

* [Bun](https://bun.sh/)
* [Rust](https://www.rust-lang.org/)
* [Tauri CLI prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS

#### Setup

```bash
# Install frontend dependencies
bun install

# Run in development mode
bun run dev

# Run Tauri development window
bun tauri dev

# Build production bundle
bun tauri build
```

## License

[MIT](LICENSE)
