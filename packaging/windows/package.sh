#!/bin/sh
# Packs a finished program into dist/: an installer, and a zip that runs from any folder.
# Runs in the shell that comes with Git, and needs Inno Setup 6.
#
#   packaging/windows/package.sh <program> <version>
set -eu

cd "$(dirname "$0")/../.."
program=$1
name=onyx-$2-windows-x86_64

rm -rf "dist/$name"
mkdir -p "dist/$name"
cp "$program" "dist/$name/onyx.exe"
cp LICENSE README.md "dist/$name/"
(cd dist && 7z a -bso0 "$name.zip" "$name")
rm -r "dist/$name"
echo "dist/$name.zip"

# 1.2.3 becomes 1.2.3.0, and 1.2.3-test.4 becomes 1.2.3.4.
case $2 in
*-test.*) number=${2%-test.*}.${2##*-test.} ;;
*) number=$2.0 ;;
esac

# Otherwise the shell takes its options for paths.
MSYS2_ARG_CONV_EXCL='*' "$(cygpath "${ISCC:-C:/Program Files (x86)/Inno Setup 6/ISCC.exe}")" \
    /Qp "/DVersion=$2" "/DNumber=$number" "/DProgram=$(cygpath -aw "$program")" 'packaging\windows\onyx.iss'
echo "dist/$name-setup.exe"
