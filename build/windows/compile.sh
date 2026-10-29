#!/usr/bin/env bash
# Run only inside the pinned image. Source mount is read-only; output is isolated.
set -euo pipefail
case "$CTP_WINDOWS_ARCH" in
  x64) triple=x86_64-w64-mingw32; target=x86_64-pc-windows-gnu ;;
  x86) triple=i686-w64-mingw32; target=i686-pc-windows-gnu ;;
  *) exit 2 ;;
esac
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR="/usr/$triple/sys-root/mingw/lib/pkgconfig:/usr/$triple/sys-root/mingw/share/pkgconfig"
export PKG_CONFIG_PATH=
export CC="$triple-gcc" CXX="$triple-g++" AR="$triple-ar"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CARGO_TARGET_I686_PC_WINDOWS_GNU_LINKER=i686-w64-mingw32-gcc
export CARGO_BUILD_JOBS="${CTP_BUILD_JOBS:-2}"
# pkg-config/cc must never discover Debian/WSL/native Linux GTK/SDL libraries.
cargo build --manifest-path /src/Cargo.toml --locked --release --bin ctp-client \
  --target "$target" --target-dir /work/target
python3 /opt/build/package.py "$triple" "$target" "$CTP_WINDOWS_ARCH"
