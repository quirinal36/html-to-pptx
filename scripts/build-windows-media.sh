#!/bin/sh
# Build the Windows media tools from the two source archives shipped with the app.
# Requires LLVM-MinGW on PATH, GNU make, pkg-config and nasm on macOS.
set -eu
sources=$(cd "${1:-.}" && pwd)
mkdir -p "${2:?Usage: build-windows-media.sh SOURCE_DIRECTORY INSTALL_PREFIX}"
prefix=$(cd "$2" && pwd)
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
mkdir "$build/x264" "$build/ffmpeg"
tar -xf "$sources/x264.tar.gz" -C "$build/x264" --strip-components=1
tar -xf "$sources/ffmpeg-9.1.tar.xz" -C "$build/ffmpeg" --strip-components=1
jobs=$(sysctl -n hw.ncpu)
cd "$build/x264"
./configure --host=x86_64-w64-mingw32 --cross-prefix=x86_64-w64-mingw32- \
  --prefix="$prefix" --enable-static --disable-cli --enable-strip
gmake -j"$jobs"
gmake install
cd "$build/ffmpeg"
export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"
./configure --prefix="$prefix" --target-os=mingw32 --arch=x86_64 --enable-cross-compile \
  --cross-prefix=x86_64-w64-mingw32- --pkg-config=pkg-config --pkg-config-flags=--static \
  --enable-gpl --enable-libx264 --enable-shared --disable-static --disable-network \
  --disable-autodetect --disable-doc --disable-debug --disable-ffplay --disable-encoders \
  --enable-encoder=libx264,aac,pcm_s16le,rawvideo,mjpeg
gmake -j"$jobs"
gmake install
