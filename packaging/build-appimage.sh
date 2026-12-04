#!/usr/bin/env bash
# Builds times-of-lore-remake-<version>-x86_64.AppImage in build/: the
# release builds of tol (the main program, started by AppRun) and tolview
# (the asset viewer, in usr/bin), SDL2 and its libraries (by linuxdeploy),
# our icon and .desktop file. No game data: the player brings their own
# Amiga disk image and NES ROM.
# Built on Ubuntu 22.04 in CI so the AppImage runs on glibc 2.35 or newer.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=${VERSION:-$(git describe --tags --always --dirty 2>/dev/null || echo dev)}
TARGET_DIR=${CARGO_TARGET_DIR:-target}
cargo build --release --locked -p tol -p tolview

mkdir -p build
APPDIR=build/AppDir
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/share/doc/times-of-lore-remake"
cp LICENSE README.md ROADMAP.md "$APPDIR/usr/share/doc/times-of-lore-remake/"
printf 'Version: %s\nSource: %s\n' "$VERSION" "$(git rev-parse HEAD 2>/dev/null || echo unknown)" \
    > "$APPDIR/usr/share/doc/times-of-lore-remake/BUILD-INFO.txt"

# Safety net: nothing that looks like original game data goes in.
bad=$(find "$APPDIR" -type f \( -iname '*.nes' -o -iname '*.fds' -o -iname '*.unf' -o -iname '*.unif' \
    -o -iname '*.adf' -o -iname '*.adz' -o -iname '*.7z' -o -iname '*.lha' -o -iname '*.chr' \) -print)
if [ -n "$bad" ]; then
    echo "refusing to package game data:"; echo "$bad"; exit 1
fi

LINUXDEPLOY=${LINUXDEPLOY:-build/linuxdeploy-x86_64.AppImage}
if [ ! -x "$LINUXDEPLOY" ]; then
    curl -fsSL -o "$LINUXDEPLOY" https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
    chmod +x "$LINUXDEPLOY"
fi
# Run the tool's AppImage without FUSE (CI runners, containers).
export APPIMAGE_EXTRACT_AND_RUN=1
export LINUXDEPLOY_OUTPUT_VERSION="$VERSION"
OUT="times-of-lore-remake-$VERSION-x86_64.AppImage"
LDAI_OUTPUT="$OUT" OUTPUT="$OUT" "$LINUXDEPLOY" --appdir "$APPDIR" \
    --executable "$TARGET_DIR/release/tol" \
    --executable "$TARGET_DIR/release/tolview" \
    --desktop-file packaging/times-of-lore-remake.desktop \
    --icon-file packaging/times-of-lore-remake.png \
    --output appimage
mv "$OUT" build/
echo "built build/$OUT"
