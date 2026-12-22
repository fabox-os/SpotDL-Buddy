#!/bin/sh
# Add SpotDL Buddy with its icon to the application menu of the current user.
set -eu
cd "$(dirname "$0")"
cargo build --release
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/lib/spotdl-buddy/spotdl-buddy"
install -Dm755 target/release/spotdl "$bin"
install -Dm644 assets/icon.png "$data/icons/hicolor/512x512/apps/spotdl-buddy.png"
install -d "$data/applications"
sed "s|^Exec=.*|Exec=\"$bin\" gui|" packaging/io.github.fabox_os.SpotDLBuddy.desktop > "$data/applications/io.github.fabox_os.SpotDLBuddy.desktop"
# entries of earlier versions
rm -f "$data/applications/spotdl-buddy.desktop" "$data/applications/spotdl.desktop"
# tell GTK that the icon folder changed
touch "$data/icons/hicolor"
echo "Installed. Look for SpotDL Buddy in your applications."
