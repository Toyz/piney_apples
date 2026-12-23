#!/usr/bin/env bash
# The Linux AppImage of piney-apples, as release.yml makes it:
#   build.sh BINARY VERSION OUT_DIR APPIMAGETOOL RUNTIME
# APPIMAGETOOL is appimagetool 1.9.1's x86_64 AppImage and RUNTIME the
# type2 runtime 20251108 (both MIT, AppImage project; the runtime has
# libfuse, LGPL-2.1, and others in it: RUNTIME.txt); release.yml fetches
# them and checks their sha256. The AppDir holds only the program, its
# .desktop file and icon: glibc, libxkbcommon, the graphics and sound
# libraries and the drivers come from the system (docs/port/launcher.md,
# "The AppImage").
set -euo pipefail
bin=$1 ver=$2 out=$3 tool=$4 runtime=$5
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$out"
app=$(mktemp -d "$out/AppDir.XXXXXX")
trap 'rm -rf "$app"' EXIT
# mktemp makes the directory 0700; it becomes the squashfs root, owned by
# root, and a user other than root could not enter it (AppRun: Permission
# denied under firejail, the AppImage catalog's test).
chmod 755 "$app"
install -Dm755 "$bin" "$app/usr/bin/piney-apples"
strip "$app/usr/bin/piney-apples"
install -Dm644 "$here/piney-apples.desktop" "$app/piney-apples.desktop"
install -Dm644 "$here/piney-apples.desktop" "$app/usr/share/applications/piney-apples.desktop"
install -Dm644 "$here/piney-apples.png" "$app/piney-apples.png"
install -Dm644 "$here/piney-apples.png" "$app/usr/share/icons/hicolor/256x256/apps/piney-apples.png"
install -Dm644 "$here/piney-apples.svg" "$app/usr/share/icons/hicolor/scalable/apps/piney-apples.svg"
ln -s piney-apples.png "$app/.DirIcon"
ln -s usr/bin/piney-apples "$app/AppRun"
root=$(cd "$here/../../.." && pwd)
install -Dm644 "$root/LICENSE-MIT" "$app/usr/share/licenses/piney-apples/LICENSE-MIT"
install -Dm644 "$root/LICENSE-APACHE" "$app/usr/share/licenses/piney-apples/LICENSE-APACHE"
install -Dm644 "$here/../assets/fonts/OFL.txt" "$app/usr/share/licenses/piney-apples/FiraSans-OFL.txt"
"$app/usr/bin/piney-apples" --licenses "$app/usr/share/licenses/piney-apples/THIRD-PARTY.txt"
install -Dm644 "$here/RUNTIME.txt" "$app/usr/share/licenses/piney-apples/AppImage-runtime.txt"
# appimagetool runs extracted, so the build needs no FUSE.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream --runtime-file "$runtime" \
  "$app" "$out/piney-apples-$ver-x86_64.AppImage"
