#!/bin/sh
# Cross-build the desktop installer and portable ZIP on macOS.
set -eu
cd "$(dirname "$0")/.."
project=$(pwd)
target=x86_64-pc-windows-gnullvm
release="$project/target/$target/release"
work=${WINDOWS_BUILD_DIR:-"$project/target/windows-tools/20261117-9.1-b35605a"}
mkdir -p "$work"
work=$(cd "$work" && pwd)

fetch() {
  if [ ! -f "$work/$1" ]; then
    curl -fL --retry 3 -o "$work/$1.part" "$3"
    mv "$work/$1.part" "$work/$1"
  fi
  (cd "$work" && echo "$2  $1" | shasum -a 256 -c -)
}
fetch llvm-mingw.tar.xz 98d340bbb8d46b09ad6886ffba88bd9d5415e131c316de48e6bd7647377446aa \
  https://github.com/mstorsjo/llvm-mingw/releases/download/20261117/llvm-mingw-20261117-ucrt-macos-universal.tar.xz
fetch ffmpeg-9.1.tar.xz 1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433 \
  https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz
x264=b35605ace3ddf7c1a5d67a2eb553f034aef41d55
fetch x264.tar.gz cd71a7515b0e9a012e1ac9b1f8415bebcaf6fc97d4db32286642ac4c0fbe24f9 \
  "https://code.videolan.org/videolan/x264/-/archive/$x264/x264-$x264.tar.gz"
sdk=1.0.3800.47
fetch webview2-sdk.nupkg 56c9f26bdd07916a2d1949fb58a5c7e434dfa1173577dca879206050c4e718db \
  "https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/$sdk/microsoft.web.webview2.$sdk.nupkg"

toolchain="$work/toolchain"
if [ ! -x "$toolchain/bin/x86_64-w64-mingw32-clang" ]; then
  mkdir -p "$toolchain"
  tar -xf "$work/llvm-mingw.tar.xz" -C "$toolchain" --strip-components=1
fi
export PATH="$toolchain/bin:$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$toolchain/bin/x86_64-w64-mingw32-clang"
export CC_x86_64_pc_windows_gnullvm="$CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER"
export CXX_x86_64_pc_windows_gnullvm="$toolchain/bin/x86_64-w64-mingw32-clang++"
export AR_x86_64_pc_windows_gnullvm="$toolchain/bin/llvm-ar"
export RC_x86_64_pc_windows_gnullvm="$toolchain/bin/x86_64-w64-mingw32-windres"
export WINDRES_x86_64_pc_windows_gnullvm="$RC_x86_64_pc_windows_gnullvm"
if [ ! -f "$work/media-prefix/bin/ffprobe.exe" ]; then
  sh scripts/build-windows-media.sh "$work" "$work/media-prefix"
fi
rustup target add "$target"
(cd desktop && npm ci && npm run build)
cargo build --release --locked --target "$target" --workspace --features tauri/custom-protocol

stage=$(mktemp -d "$work/package.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/HTML to PowerPoint"
licenses="$app/third-party"
mkdir -p "$licenses/media-sources" "$app/media-tools"
cp LICENSE-MIT LICENSE-APACHE "$app/"
cp "$release/html-to-pptx-desktop.exe" "$app/HTML to PowerPoint.exe"
cp "$release/html-to-pptx.exe" "$release/WebView2Loader.dll" "$toolchain/x86_64-w64-mingw32/bin/libunwind.dll" "$app/"
cp "$work/media-prefix/bin/"*.exe "$work/media-prefix/bin/"*.dll "$app/media-tools/"
cp "$work/ffmpeg-9.1.tar.xz" "$work/x264.tar.gz" scripts/build-windows-media.sh "$licenses/media-sources/"
tar -xOf "$work/ffmpeg-9.1.tar.xz" ffmpeg-9.1/COPYING.GPLv2 > "$licenses/FFmpeg-GPLv2.txt"
tar -xOf "$work/x264.tar.gz" "x264-$x264/COPYING" > "$licenses/x264-COPYING.txt"
cp "$toolchain/LICENSE.TXT" "$licenses/LLVM-LICENSE.txt"
cp "$toolchain/x86_64-w64-mingw32/share/mingw32/"COPYING*.txt "$licenses/"
unzip -p "$work/webview2-sdk.nupkg" LICENSE.txt > "$licenses/WebView2-LICENSE.txt"
unzip -p "$work/webview2-sdk.nupkg" NOTICE.txt > "$licenses/WebView2-NOTICE.txt"
unzip -p "$work/webview2-sdk.nupkg" runtimes/win-x64/native/WebView2Loader.dll > "$stage/loader.dll"
cmp "$app/WebView2Loader.dll" "$stage/loader.dll"

python3 - "$app" "$stage/resources.json" <<'PY'
import json, sys
from pathlib import Path
app, config = map(Path, sys.argv[1:])
# The bundler supplies the GUI. The gnullvm target also needs its loader DLL staged explicitly.
resources = {str(p): p.relative_to(app).as_posix() for p in sorted(app.rglob("*"))
             if p.is_file() and p.name != "HTML to PowerPoint.exe"}
config.write_text(json.dumps({"bundle": {"resources": resources}}))
PY
(cd desktop && npm run tauri bundle -- --target "$target" --ci --config "$stage/resources.json")
version=$(node -p "require('./desktop/src-tauri/tauri.conf.json').version")
installer="$release/bundle/nsis/HTML to PowerPoint_${version}_x64-setup.exe"
7zz x -y "-o$stage/installed" "$installer" >/dev/null
python3 - "$app" "$stage/installed" <<'PY'
import filecmp, sys
from pathlib import Path
app, installed = map(Path, sys.argv[1:])
for p in (p for p in app.rglob("*") if p.is_file()):
    if p.name == "HTML to PowerPoint.exe":
        # NSIS stamps the GUI executable to record its bundle type.
        assert (installed / "html-to-pptx-desktop.exe").is_file()
    else:
        assert filecmp.cmp(p, installed / p.relative_to(app), shallow=False), p
PY
name="HTML-to-PowerPoint-$version-windows-x64"
destination="$project/dist/windows-x64"
mkdir -p "$destination"
(cd "$stage" && zip -q -r "$name-portable.zip" "HTML to PowerPoint")
unzip -tq "$stage/$name-portable.zip"
cp "$installer" "$destination/$name-setup.exe"
mv "$stage/$name-portable.zip" "$destination/"
