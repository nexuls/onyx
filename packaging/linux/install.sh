#!/bin/sh
# Installs Onyx with its icon and its entry in the menu of the desktop.
#
#   packaging/linux/install.sh              for this user, below ~/.local
#   sudo PREFIX=/usr/local packaging/linux/install.sh
#
# In a downloaded package it takes the program from there. Otherwise it builds a
# release first, unless ONYX_BINARY names a program that is ready.
# The desktop finds the icon of the window by the name of the entry, so that name
# has to stay the `app_id` in `app/onyx/src/main.rs`.
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
prefix=${PREFIX:-$HOME/.local}
brand=$root/assets/brand/onyx
icons=$prefix/share/icons/hicolor

binary=${ONYX_BINARY:-}
if [ -z "$binary" ] && [ -f "$root/onyx" ]; then
    binary=$root/onyx
fi
if [ -z "$binary" ]; then
    (cd "$root" && cargo build --release -p onyx)
    binary=${CARGO_TARGET_DIR:-$root/target}/release/onyx
fi

install -Dm755 "$binary" "$prefix/bin/onyx"
install -Dm644 "$root/packaging/linux/onyx.desktop" "$prefix/share/applications/onyx.desktop"
for size in 16 24 32 48 64 128 256 512; do
    install -Dm644 "$brand/png/icon-$size.png" "$icons/${size}x$size/apps/onyx.png"
done
install -Dm644 "$brand/icon.svg" "$icons/scalable/apps/onyx.svg"
install -Dm644 "$brand/symbolic.svg" "$icons/symbolic/apps/onyx-symbolic.svg"

# Desktops read these lists. Those that have none look at the files themselves.
if command -v update-desktop-database >/dev/null; then
    update-desktop-database -q "$prefix/share/applications" || true
fi
if [ -f "$icons/index.theme" ] && command -v gtk-update-icon-cache >/dev/null; then
    gtk-update-icon-cache -qtf "$icons" || true
fi

echo "installed Onyx in $prefix"
