#!/usr/bin/env bash
# The Linux AppImage of piney-apples, as release.yml makes it:
#   build.sh BINARY VERSION OUT_DIR APPIMAGETOOL RUNTIME
# APPIMAGETOOL is appimagetool 1.9.1's x86_64 AppImage and RUNTIME the
# type2 runtime 20251108 (both MIT, AppImage project); release.yml fetches
# them and checks their sha256. The AppDir holds the program, its .desktop
# file and icon, and libxkbcommon with its X11 half; glibc, the graphics and
# sound libraries and the drivers come from the system (docs/port/launcher.md,
# "The AppImage"). Run on Debian or Ubuntu: dpkg names the libraries' licences.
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
# libxkbcommon-x11 is not on every system (the AppImage catalog's test has
# none), so it rides along with libxkbcommon and libxcb-xkb, which it needs;
# the program finds them through its RUNPATH, $ORIGIN/../lib.
for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
  path=$(ldconfig -p | awk -v l="$lib" '$1 == l && /x86-64/ {print $NF; exit}')
  [ -n "$path" ] || { echo "build.sh: $lib not found" >&2; exit 1; }
  install -Dm644 "$(readlink -f "$path")" "$app/usr/lib/$lib"
  pkg=$(dpkg -S "$lib" | head -1 | cut -d: -f1)
  install -Dm644 "/usr/share/doc/$pkg/copyright" "$app/usr/share/licenses/$pkg/copyright"
done
patchelf --set-rpath '$ORIGIN/../lib' "$app/usr/bin/piney-apples"
# A RUNPATH serves only its own object's needs: the X11 half finds
# libxkbcommon and libxcb-xkb beside itself through its own.
for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
  patchelf --set-rpath '$ORIGIN' "$app/usr/lib/$lib"
done
# Every library the AppDir holds is the one the program loads (paths compared
# resolved: ldd prints $ORIGIN's as the loader made it).
loaded=$(ldd "$app/usr/bin/piney-apples")
for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
  got=$(awk -v l="$lib" '$1 == l {print $3}' <<<"$loaded")
  if [ -z "$got" ] || [ "$(readlink -f "$got")" != "$(readlink -f "$app/usr/lib/$lib")" ]; then
    echo "build.sh: $lib is not loaded from the AppDir:" >&2
    echo "$loaded" >&2
    exit 1
  fi
done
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
# appimagetool runs extracted, so the build needs no FUSE.
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream --runtime-file "$runtime" \
  "$app" "$out/piney-apples-$ver-x86_64.AppImage"
