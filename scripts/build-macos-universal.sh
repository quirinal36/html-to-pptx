#!/bin/sh
# Build one app for both Intel and Apple Silicon Macs on a macOS host.
set -eu
cd "$(dirname "$0")/.."
project=$(pwd)
rustup target add aarch64-apple-darwin x86_64-apple-darwin
(cd desktop && npm ci && npm run tauri build -- --target universal-apple-darwin --bundles app -- --locked)
app="$project/target/universal-apple-darwin/release/bundle/macos/HTML to PowerPoint.app"
lipo "$app/Contents/MacOS/html-to-pptx-desktop" -verify_arch x86_64 arm64
codesign --verify --deep --strict "$app"
version=$(node -p "require('./desktop/src-tauri/tauri.conf.json').version")
destination="$project/dist/macos-universal"
mkdir -p "$destination"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
ditto "$app" "$stage/HTML to PowerPoint.app"
cp LICENSE-MIT LICENSE-APACHE "$stage/"
cp .github/release-notes.md "$stage/README.md"
ditto -c -k --sequesterRsrc "$stage" "$destination/HTML-to-PowerPoint-$version-macos-universal.zip"
unzip -tq "$destination/HTML-to-PowerPoint-$version-macos-universal.zip"
