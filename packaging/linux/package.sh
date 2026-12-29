#!/bin/sh
# Packs a finished program with all that install.sh needs, into dist/.
#
#   packaging/linux/package.sh <program> <version>
#
# The files lie as they do in the repository, so that install.sh works in both.
set -eu

program=$1
name=onyx-$2-linux-$(uname -m)
cd "$(dirname "$0")/../.."

rm -rf "dist/$name"
mkdir -p "dist/$name/packaging/linux" "dist/$name/assets/brand/onyx"
install -m755 "$program" "dist/$name/onyx"
cp packaging/linux/install.sh packaging/linux/onyx.desktop "dist/$name/packaging/linux/"
cp -r assets/brand/onyx/png assets/brand/onyx/icon.svg assets/brand/onyx/symbolic.svg \
    "dist/$name/assets/brand/onyx/"
cp LICENSE README.md "dist/$name/"
tar -C dist -czf "dist/$name.tar.gz" "$name"
rm -r "dist/$name"
echo "dist/$name.tar.gz"
