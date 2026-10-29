#!/usr/bin/env bash
# LGPL-only shared FFmpeg/ffplay; includes AVI/Indeo5 for the retail intro.
# No GPL/nonfree libraries; corresponding source accompanies every bundle.
set -euo pipefail
case "$1" in
  x64) triple=x86_64-w64-mingw32; arch=x86_64 ;;
  x86) triple=i686-w64-mingw32; arch=x86 ;;
  *) exit 2 ;;
esac
curl --fail --location --retry 4 https://ffmpeg.org/releases/ffmpeg-7.1.1.tar.xz -o /opt/sources/ffmpeg-7.1.1.tar.xz
echo '733984395e0dbbe5c046abda2dc49a5544e7e0e1e2366bba849222ae9e3a03b1  /opt/sources/ffmpeg-7.1.1.tar.xz' | sha256sum -c -
mkdir -p /tmp/ffmpeg
tar -xf /opt/sources/ffmpeg-7.1.1.tar.xz -C /tmp/ffmpeg --strip-components=1
cd /tmp/ffmpeg
export PKG_CONFIG_LIBDIR="/usr/$triple/sys-root/mingw/lib/pkgconfig:/usr/$triple/sys-root/mingw/share/pkgconfig"
./configure --prefix=/opt/ffmpeg --target-os=mingw32 --arch="$arch" \
  --cross-prefix="$triple-" --enable-cross-compile --pkg-config=pkg-config \
  --disable-autodetect --disable-x86asm --disable-doc --disable-debug \
  --disable-static --enable-shared --disable-ffmpeg --disable-ffprobe \
  --enable-sdl2 --enable-ffplay --disable-network
# Bound memory on small CI hosts; callers can bound the container as well.
make -j2
make install
cp COPYING.LGPLv2.1 /opt/ffmpeg/
rm -rf /tmp/ffmpeg
