#!/bin/sh
# Installs, starts, updates and removes Onyx with the finished installer, without a
# window. Runs in the shell that comes with Git. It removes an installed Onyx!
#
#   packaging/windows/try.sh <program> <version>
set -eu

cd "$(dirname "$0")/../.."
place=$(cygpath -m "$(mktemp -d)")/Onyx
run() {
    MSYS2_ARG_CONV_EXCL='*' "$@" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
}

setup=dist/onyx-$2-windows-x86_64-setup.exe
run "$setup" "/DIR=$(cygpath -w "$place")"
cmp "$1" "$place/onyx.exe"
packaging/starts.sh "$place/onyx.exe"

# An update finds the folder by itself, and replaces what is there.
echo old >"$place/onyx.exe"
run "$setup"
cmp "$1" "$place/onyx.exe"

run "$place/unins000.exe"
# It goes on for a moment, to remove itself.
for _ in $(seq 30); do
    if [ ! -e "$place" ]; then
        echo "installed, started, updated and removed"
        exit
    fi
    sleep 1
done
echo "something was left behind:" >&2
ls -la "$place" >&2
exit 1
