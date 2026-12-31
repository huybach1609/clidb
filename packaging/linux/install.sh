#!/bin/sh
# Install a built clidb into a packaging root: install.sh <binary> <destdir>
set -eu
bin=$1
dest=$2
here=$(dirname "$(readlink -f "$0")")
id=vn.io.weback1609.clidb

install -Dm755 "$bin" "$dest/usr/bin/clidb"
install -Dm644 "$here/$id.desktop" "$dest/usr/share/applications/$id.desktop"
for size in 32 64 128 256 512; do
  install -Dm644 "$here/icons/$size.png" "$dest/usr/share/icons/hicolor/${size}x$size/apps/$id.png"
done
for font in Inter JetBrainsMono; do
  install -Dm644 "$here/../../crates/desktop/assets/fonts/LICENSE-$font" \
    "$dest/usr/share/licenses/clidb/LICENSE-$font"
done
