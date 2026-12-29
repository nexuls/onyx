#!/bin/sh
# Packs a finished program into dist/. Runs in the shell that comes with Git.
#
#   packaging/windows/package.sh <program> <version>
set -eu

program=$1
name=onyx-$2-windows-x86_64
cd "$(dirname "$0")/../.."

rm -rf "dist/$name"
mkdir -p "dist/$name"
cp "$program" "dist/$name/onyx.exe"
cp LICENSE README.md "dist/$name/"
(cd dist && 7z a -bso0 "$name.zip" "$name")
rm -r "dist/$name"
echo "dist/$name.zip"
