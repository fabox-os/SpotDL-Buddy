#!/bin/sh
# Wrap target/release/spotdl in an AppImage. Needs appimagetool in $APPIMAGETOOL.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
dir="$(mktemp -d)/SpotDL_Buddy.AppDir"
install -Dm755 target/release/spotdl "$dir/usr/bin/spotdl-buddy"
install -Dm644 packaging/io.github.fabox_os.SpotDLBuddy.desktop "$dir/io.github.fabox_os.SpotDLBuddy.desktop"
install -Dm644 packaging/io.github.fabox_os.SpotDLBuddy.desktop "$dir/usr/share/applications/io.github.fabox_os.SpotDLBuddy.desktop"
install -Dm644 assets/icon.png "$dir/spotdl-buddy.png"
install -Dm644 assets/icon.png "$dir/usr/share/icons/hicolor/512x512/apps/spotdl-buddy.png"
install -Dm644 packaging/io.github.fabox_os.SpotDLBuddy.appdata.xml "$dir/usr/share/metainfo/io.github.fabox_os.SpotDLBuddy.appdata.xml"
install -Dm644 LICENSE "$dir/usr/share/doc/spotdl-buddy/LICENSE"
install -Dm644 README.md "$dir/usr/share/doc/spotdl-buddy/README.md"
cat > "$dir/AppRun" <<'END'
#!/bin/sh
exec "$(dirname "$(readlink -f "$0")")/usr/bin/spotdl-buddy" "$@"
END
chmod +x "$dir/AppRun"
mkdir -p dist
ARCH=x86_64 "${APPIMAGETOOL:?}" --appimage-extract-and-run "$dir" "dist/spotdl-buddy-$version-linux-x86_64.AppImage"
