#!/bin/sh
# Cross-compile for 64-bit Windows and put the result in dist/.
set -eu
cd "$(dirname "$0")"
cargo build --release --target x86_64-pc-windows-gnu
name=spotdl-buddy-4.6.0-windows-x64
mkdir -p "dist/$name"
cp README.md "dist/$name/"
cp target/x86_64-pc-windows-gnu/release/spotdl-gui.exe "dist/$name/SpotDL Buddy.exe"
cp target/x86_64-pc-windows-gnu/release/spotdl.exe "dist/$name/spotdl-buddy-cli.exe"
cp assets/LICENSE-Lato.txt "dist/$name/"
cp LICENSE "dist/$name/LICENSE.txt"
cp LICENSE-spotDL.txt "dist/$name/"
x86_64-w64-mingw32-strip "dist/$name/SpotDL Buddy.exe" "dist/$name/spotdl-buddy-cli.exe"
(cd dist && rm -f "$name.zip" && python3 -I -m zipfile -c "$name.zip" "$name")
ls -lh "dist/$name.zip"
