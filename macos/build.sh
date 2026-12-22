#!/bin/sh
# Build "SpotDL Buddy.app" on a Mac: the Rust core as a static library, the window in SwiftUI.
set -eu
cd "$(dirname "$0")/.."
[ "$(uname)" = Darwin ] || { echo "Run this on a Mac." >&2; exit 1; }
command -v cargo >/dev/null || { echo "Install Rust first: https://rustup.rs" >&2; exit 1; }
command -v swiftc >/dev/null || { echo "Install the Swift compiler: xcode-select --install" >&2; exit 1; }

export MACOSX_DEPLOYMENT_TARGET=13.0
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# this Mac's processor, or both with UNIVERSAL=1
arches="$(uname -m)"
[ -z "${UNIVERSAL:-}" ] || arches="arm64 x86_64"

app="dist/SpotDL Buddy.app"
rm -rf "dist/SpotDL Buddy.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
built="$(mktemp -d)"
for arch in $arches; do
    target="$(echo "$arch" | sed 's/arm64/aarch64/')-apple-darwin"
    cargo rustc --release --lib --no-default-features --crate-type staticlib --target "$target"
    swiftc -O -swift-version 5 -parse-as-library -target "$arch-apple-macos13.0" \
        -import-objc-header macos/bridge.h macos/Sources/*.swift \
        "target/$target/release/libspotdl.a" -liconv \
        -framework Security -framework CoreFoundation -framework SystemConfiguration \
        -o "$built/$arch"
done
lipo -create "$built"/* -output "$app/Contents/MacOS/SpotDL Buddy"

icons="$(mktemp -d)/spotdl.iconset"
mkdir -p "$icons"
for size in 16 32 128 256; do
    sips -z $size $size assets/icon.png --out "$icons/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z $double $double assets/icon.png --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/spotdl.icns"

cat > "$app/Contents/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
    <key>CFBundleName</key><string>SpotDL Buddy</string>
    <key>CFBundleIdentifier</key><string>io.github.spotdl.buddy</string>
    <key>CFBundleExecutable</key><string>SpotDL Buddy</string>
    <key>CFBundleIconFile</key><string>spotdl</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
</dict></plist>
END
cp README.md LICENSE assets/LICENSE-Lato.txt "$app/Contents/Resources/"
codesign --force --sign - "$app"
echo "Built $PWD/$app"

# a disk image to drag the app out of
kind=universal
[ -n "${UNIVERSAL:-}" ] || kind="$(uname -m)"
staging="$(mktemp -d)"
cp -R "$app" "$staging/"
ln -s /Applications "$staging/Applications"
hdiutil create -volname "SpotDL Buddy" -srcfolder "$staging" -ov -format UDZO "dist/spotdl-buddy-$version-macos-$kind.dmg"
