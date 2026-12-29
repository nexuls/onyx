#!/bin/sh
# Fails if a program ends by itself soon after its start, in an empty home of its own.
#
#   packaging/starts.sh <program>
#
# Give it a screen: on Linux, Onyx also goes on without any, and shows nothing.
set -eu

home=$(mktemp -d)
# Programs of Windows do not know the paths of this shell.
if command -v cygpath >/dev/null; then
    home=$(cygpath -m "$home")
fi
log=$home/log.txt
HOME=$home USERPROFILE=$home APPDATA=$home LOCALAPPDATA=$home \
    XDG_CONFIG_HOME=$home XDG_DATA_HOME=$home XDG_CACHE_HOME=$home \
    "$1" >"$log" 2>&1 &
program=$!
sleep 15
if kill -0 "$program" 2>/dev/null; then
    kill "$program"
    wait "$program" 2>/dev/null || true
    result=0
    echo "it runs"
else
    code=0
    wait "$program" || code=$?
    echo "it ended by itself with $code"
    result=1
fi
cat "$log"
rm -rf "$home" 2>/dev/null || true
exit "$result"
