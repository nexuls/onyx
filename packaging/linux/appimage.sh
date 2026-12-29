#!/bin/sh
# Makes an AppImage from a finished program, in dist/: one file that runs without being
# installed.
#
#   packaging/linux/appimage.sh <program> <version>
#
# It needs curl and patchelf. The two tools of AppImage are loaded in a fixed version and
# checked, since the second one becomes a part of what users run.
set -eu

program=$1
arch=$(uname -m)
cd "$(dirname "$0")/../.."
file=dist/onyx-$2-linux-$arch.AppImage

case $arch in
x86_64)
    tool_sum=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
    runtime_sum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    ;;
aarch64)
    tool_sum=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158
    runtime_sum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
    ;;
*)
    echo "no AppImage for $arch" >&2
    exit 1
    ;;
esac

tools=target/appimage
mkdir -p "$tools" dist
load() { # <address below github.com/AppImage> <checksum> <file>
    if ! echo "$2  $3" | sha256sum --check --status 2>/dev/null; then
        curl -fsSL --retry 3 -o "$3" "https://github.com/AppImage/$1"
        echo "$2  $3" | sha256sum --check --quiet
    fi
}
load "appimagetool/releases/download/1.9.1/appimagetool-$arch.AppImage" \
    "$tool_sum" "$tools/appimagetool-$arch"
load "type2-runtime/releases/download/20251108/runtime-$arch" \
    "$runtime_sum" "$tools/runtime-$arch"
chmod +x "$tools/appimagetool-$arch"

folder=$tools/Onyx.AppDir
rm -rf "$folder"
brand=assets/brand/onyx
install -Dm755 "$program" "$folder/usr/bin/onyx"
install -Dm644 packaging/linux/onyx.desktop "$folder/usr/share/applications/onyx.desktop"
install -Dm644 "$brand/icon.svg" "$folder/usr/share/icons/hicolor/scalable/apps/onyx.svg"
install -Dm644 "$brand/png/icon-256.png" "$folder/usr/share/icons/hicolor/256x256/apps/onyx.png"
install -Dm644 LICENSE "$folder/usr/share/licenses/onyx/LICENSE"
cp packaging/linux/onyx.desktop "$folder/onyx.desktop"
cp "$brand/png/icon-256.png" "$folder/onyx.png"
ln -s onyx.png "$folder/.DirIcon"
# A link and no script, so that shells and programs started by Onyx get no odd settings.
ln -s usr/bin/onyx "$folder/AppRun"

# Not every desktop has these. All others belong to the system or its graphics driver.
for name in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
    found=$(ldd "$program" | awk -v name="$name" '$1 == name { print $3 }')
    install -Dm644 "$found" "$folder/usr/lib/$name"
    patchelf --set-rpath "\$ORIGIN" "$folder/usr/lib/$name"
done
patchelf --set-rpath "\$ORIGIN/../lib" "$folder/usr/bin/onyx"

# Works also where nothing can be mounted, as in a container.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$arch VERSION=$2 "$tools/appimagetool-$arch" --no-appstream \
    --runtime-file "$tools/runtime-$arch" "$folder" "$file"
rm -r "$folder"
echo "$file"
