#!/bin/sh
# Installs and starts the finished packages, as a user would.
#
#   packaging/linux/try.sh <version>
#
# Give it a screen, for example with xvfb-run.
set -eu

name=onyx-$1-linux-$(uname -m)
cd "$(dirname "$0")/../.."
place=$(mktemp -d)
trap 'rm -r "$place"' EXIT

tar -C "$place" -xzf "dist/$name.tar.gz"
PREFIX=$place/installed "$place/$name/packaging/linux/install.sh"
packaging/starts.sh "$place/installed/bin/onyx"
packaging/starts.sh "dist/$name.AppImage"
