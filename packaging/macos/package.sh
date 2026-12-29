#!/bin/sh
# Makes Onyx.app from a finished program, and packs it into dist/.
#
#   packaging/macos/package.sh <program> <version>
#
# It is signed without a certificate of Apple, which Macs with Apple's own processors
# need to start it at all. macOS still asks the user before the first start.
set -eu

program=$1
version=$2
name=onyx-$version-macos-$(uname -m)
cd "$(dirname "$0")/../.."
app=dist/Onyx.app

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$program" "$app/Contents/MacOS/onyx"
cp assets/brand/onyx/onyx.icns "$app/Contents/Resources/"
cp LICENSE "$app/Contents/Resources/"
sed "s/@VERSION@/$version/" packaging/macos/Info.plist >"$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
# Unlike zip, ditto keeps all that belongs to a bundle.
ditto -c -k --keepParent "$app" "dist/$name.zip"
rm -r "$app"
echo "dist/$name.zip"
