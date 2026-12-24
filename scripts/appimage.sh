#!/bin/sh
# Builds target/appimage/Photograph-<version>-<arch>.AppImage from the release build,
# as UnAmp does; the release workflow attaches it (ADR-0030). The binary links
# the desktop's libc and GLib/GIO (for GVfs, ADR-0029), and opens Wayland, X11
# and Vulkan at run time, so the AppDir is the binary, the launcher and the
# icon, with nothing else bundled.
# appimagetool is used from PATH, or else fetched once into target/appimage-tools
# (APPIMAGETOOL=path picks another). It runs extracted, so FUSE isn't needed to build.
set -eu
cd "$(dirname "$0")/.."

APP=photograph
ARCH=${ARCH:-$(uname -m)}
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
OUT=target/appimage
APPDIR=$OUT/Photograph.AppDir
TOOLS=target/appimage-tools

cargo build --release --bin $APP

rm -rf "$APPDIR"
install -Dm755 target/release/$APP "$APPDIR/usr/bin/$APP"
install -Dm644 packaging/linux/$APP.desktop "$APPDIR/usr/share/applications/$APP.desktop"
install -Dm644 packaging/linux/$APP.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/$APP.svg"
install -Dm644 assets/$APP-icon-128.png "$APPDIR/usr/share/icons/hicolor/128x128/apps/$APP.png"

# appimagetool wants the launcher and icon at the top, and AppRun to start the app.
cp "$APPDIR/usr/share/applications/$APP.desktop" "$APPDIR/$APP.desktop"
cp packaging/linux/$APP.svg "$APPDIR/$APP.svg"
cp assets/$APP-icon-128.png "$APPDIR/.DirIcon"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE=$(dirname "$(readlink -f "$0")")
exec "$HERE/usr/bin/photograph" "$@"
EOF
chmod 755 "$APPDIR/AppRun"

tool=${APPIMAGETOOL:-$(command -v appimagetool || true)}
if [ -z "$tool" ]; then
	tool=$TOOLS/appimagetool-$ARCH.AppImage
	if [ ! -x "$tool" ]; then
		mkdir -p "$TOOLS"
		curl -fL -o "$tool.part" \
			"https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"
		chmod 755 "$tool.part"
		mv "$tool.part" "$tool"
	fi
fi

target=$OUT/Photograph-$VERSION-$ARCH.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$ARCH "$tool" --no-appstream "$APPDIR" "$target"
echo "Built $target"
