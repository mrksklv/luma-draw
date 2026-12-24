#!/bin/sh
set -eu
cd "$(dirname "$0")"
cargo build --release --locked
release="${CARGO_TARGET_DIR:-target}/release"
app="$release/Luma.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp Info.plist "$app/Contents/"
cp "$release/luma" "$app/Contents/MacOS/luma"
cp LICENSE "$app/Contents/Resources/"
cp assets/luma.icns "$app/Contents/Resources/"
cp models/LICENSE "$app/Contents/Resources/Models-LICENSE"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
printf 'Built %s\n' "$app"
