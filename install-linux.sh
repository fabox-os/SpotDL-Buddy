#!/bin/sh
# Add SpotDL Buddy with its icon to the application menu of the current user.
set -eu
cd "$(dirname "$0")"
cargo build --release
data="${XDG_DATA_HOME:-$HOME/.local/share}"
install -Dm755 target/release/spotdl "$HOME/.local/lib/spotdl-rs/spotdl"
install -Dm644 assets/icon.png "$data/icons/hicolor/512x512/apps/spotdl.png"
# songs are saved relative to where the app runs, so start it in the music folder
music="$(xdg-user-dir MUSIC 2>/dev/null || echo "$HOME/Music")"
mkdir -p "$data/applications" "$music"
cat > "$data/applications/spotdl.desktop" <<END
[Desktop Entry]
Type=Application
Name=SpotDL Buddy
Comment=Download your music
Exec="$HOME/.local/lib/spotdl-rs/spotdl" gui
Icon=spotdl
Path=$music
StartupWMClass=spotdl
Categories=AudioVideo;Audio;
Terminal=false
END
# tell GTK that the icon folder changed
touch "$data/icons/hicolor"
echo "Installed. Look for SpotDL Buddy in your applications."
