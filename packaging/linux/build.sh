#!/bin/sh
# Build release archives into target/dist: build.sh [tar] [deb] [appimage]
set -eu
here=$(dirname "$(readlink -f "$0")")
root=$(readlink -f "$here/../..")
cd "$root"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/desktop/Cargo.toml | head -n1)
target=${CARGO_TARGET_DIR:-$root/target}
dist=$target/dist
[ $# -gt 0 ] || set -- tar deb

cargo build --release --locked -p clidb-gpui

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sh "$here/install.sh" "$target/release/clidb" "$work/root"
mkdir -p "$dist"

for format in "$@"; do
  case $format in
    tar)
      tar -C "$work/root" --owner=0 --group=0 -czf "$dist/clidb_${version}_x86_64.tar.gz" usr
      ;;
    deb)
      mkdir -p "$work/deb"
      cat > "$work/deb/control" <<END
Package: clidb
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: huybach1609 <huybach1609@gmail.com>
Installed-Size: $(du -sk "$work/root" | cut -f1)
Depends: libc6, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libfontconfig1, libfreetype6, libvulkan1, libwayland-client0, hicolor-icon-theme
Recommends: policykit-1 | pkexec, mesa-vulkan-drivers
Homepage: https://github.com/huybach1609/clidb
Description: Save and run CLI commands
END
      echo 2.0 > "$work/deb/debian-binary"
      tar -C "$work/deb" --owner=0 --group=0 -czf "$work/deb/control.tar.gz" ./control
      tar -C "$work/root" --owner=0 --group=0 -czf "$work/deb/data.tar.gz" ./usr
      rm -f "$dist/clidb_${version}_amd64.deb"
      (cd "$work/deb" && ar rc "$dist/clidb_${version}_amd64.deb" debian-binary control.tar.gz data.tar.gz)
      ;;
    appimage)
      # Needs linuxdeploy on PATH.
      (cd "$dist" && LINUXDEPLOY_OUTPUT_VERSION=$version linuxdeploy \
        --appdir "$work/AppDir" \
        --executable "$target/release/clidb" \
        --desktop-file "$here/vn.io.weback1609.clidb.desktop" \
        --icon-file "$here/icons/256.png" \
        --icon-filename vn.io.weback1609.clidb \
        --output appimage)
      ;;
    *)
      echo "unknown format: $format" >&2
      exit 2
      ;;
  esac
done
ls -lh "$dist"
