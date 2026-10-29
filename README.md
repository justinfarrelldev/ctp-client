# CTP Client

A custom Call to Power client for strategic civilization gameplay.

**IMPORTANT: THIS REPO IS IN EARLY DEVELOPMENT. The features below will not be complete, and should act as a plan rather than a complete feature set**

Implementation priorities, every remaining detailed checklist, completed evidence and the single33-reference acceptance ledger are indexed in [PLAN.md](PLAN.md).

## Description

This client provides a modern interface for connecting to and playing Call to Power games with enhanced features and improved user experience. Built with Rust for performance and safety, this client aims to deliver a robust gaming experience.

## Features

- **Network Multiplayer Support**: Connect and play with other players online
- **Advanced Game State Management**: Efficient handling of complex game states
- **Modern UI/UX Design**: Clean and intuitive user interface
- **Cross-platform Builds**: Windows x86/x64 (portable MinGW or native MSVC), Debian/Ubuntu x64 and Arch Linux x64; native validation status is tracked in [PLAN.md](PLAN.md)
- **High Performance**: Built with Rust for optimal performance
- **Memory Safety**: Leverages Rust's safety guarantees
- **Accessible Intro Video Controls**: Skip the opening cinematic instantly using keyboard, mouse, or controller input

## Installation

```bash
# Clone the repository
git clone https://github.com/user/ctp-client.git
cd ctp-client

# Install the platform's native dependencies first (see Building below).
# Build using the committed dependency versions.
cargo build --locked --release

# Run the client
cargo run --release
```

### Display modes and intro movies

Choose **Fullscreen**, **Borderless**, or **Windowed** under **Options → Graphics**.
Fullscreen is the default; game-window changes apply immediately and are saved.
The next intro playback uses that saved choice, including the VLC fallback.
External movie players use desktop fullscreen for both fullscreen choices;
Windowed movies use the saved size with normal window decorations. They have no
portable maximize option; the game window still requests maximization as usual.

### Fonts

The client prefers **Times New Roman and Arial**, as selected by the original
CTP2 English layouts—not one replacement font everywhere. Standard controls use
Times New Roman Bold 10 pt; headers use Times New Roman 8 pt, grey titles 14 pt,
and map labels Arial Bold 9 pt. Per-control overrides retain their declared face,
size and style. Source points are interpreted at the original 96 DPI; existing
viewport scaling remains unchanged. This is not a claim of complete screen or
old FreeType/Windows raster parity.

**Linux often does not include these Microsoft fonts.** Install them separately
and restart the client:

**Debian** (enable `contrib` in your Debian APT sources first; for Deb822
`.sources` files, add it to `Components:`):

```bash
sudo apt update
sudo apt install ttf-mscorefonts-installer fontconfig
fc-cache -f
```

**Arch Linux:** `ttf-ms-fonts` is an **AUR** package, not an official `pacman`
package. Review its build files and Microsoft license before building, as your
normal user (do not run `makepkg` as root):

```bash
sudo pacman -S --needed base-devel git fontconfig
git clone https://aur.archlinux.org/ttf-ms-fonts.git
cd ttf-ms-fonts
less PKGBUILD
makepkg -si
fc-cache -f
```

These packages download Microsoft's core fonts during installation. Accept their
license only if you agree to its terms. They include Times New Roman and Arial,
**not Lucida Console** (used by the original debug console; this is not a new
client console feature). Fontconfig can help inspect availability:

```bash
fc-match 'Times New Roman'
fc-match 'Arial'
```

Check the returned family: `fc-match` may report a substitute when a font is
missing. The client searches the Debian/Arch package directories directly.

For open-licensed substitutes instead:

```bash
# Debian
sudo apt install fonts-liberation
# Arch
sudo pacman -S --needed ttf-liberation
```

Fallback order is matching Liberation Serif/Sans, then DejaVu, then GNU FreeFont,
preserving family/weight/slant. Substitutes are not visually identical originals.

**Licensing:** Times New Roman/Arial are proprietary, not covered by this client's
license. No fonts are bundled or automatically installed/downloaded by the client;
package installation is a separate user action. Do not copy Windows/game font
files into a client release without appropriate redistribution permission.
Game-bundled fonts have separate terms and remain disabled unless you independently
have permission and opt in with `CTP_USE_GAME_FONTS=1`. See
[font policy and licensing](FONT-LICENSES.md) for sources and limitations.

## Development

### Prerequisites

- **Rust 1.86 or later**, installed with [rustup](https://rustup.rs/) (edition 2024;
  Debian's older distribution Rust is insufficient).
- Cargo and `cargo-make`: `cargo install cargo-make --locked`.
- Native **GTK4, SDL2, SDL2_image, SDL2_ttf and SDL2_mixer** development libraries,
  plus the platform compiler and `pkg-config`/`pkgconf` below. SDL3 alone is not enough.

### Building

`Makefile.toml` retains its existing tasks and is protected by repository policy.
The additional platform setup/build tasks live in **`Makefile.platforms.toml`**,
which extends it without changing test/lint rules. Select it explicitly:

#### Debian / Ubuntu (x64)

```bash
cargo make --makefile Makefile.platforms.toml install-deps-debian
# Equivalent native packages:
# sudo apt-get update
# sudo apt-get install -y build-essential pkg-config libgtk-4-dev libsdl2-dev libsdl2-image-dev libsdl2-ttf-dev libsdl2-mixer-dev libx11-dev
rustup target add x86_64-unknown-linux-gnu
cargo make --makefile Makefile.platforms.toml build-debian-linux
```

Debian 12's GTK4/SDL2 libraries are sufficient. This remains a native GNU/Linux
build; Windows dependency installation does not replace or affect Debian setup.

#### Arch Linux (x64)

```bash
# Performs a full upgrade, avoiding unsupported Arch partial upgrades.
cargo make --makefile Makefile.platforms.toml install-deps-arch
# Equivalent command:
# sudo pacman -Syu --needed base-devel pkgconf gtk4 sdl2-compat sdl2_image sdl2_ttf sdl2_mixer libx11
rustup target add x86_64-unknown-linux-gnu
cargo make --makefile Makefile.platforms.toml build-arch-linux
```

Official Arch supports x86_64, not i686. `sdl2-compat` supplies its SDL2 API;
retain the **SDL2** image/ttf/mixer packages, not SDL3 companion libraries.

Both Linux commands produce `target/x86_64-unknown-linux-gnu/release/ctp-client`.
Build on each distribution: a binary built on a newer Arch glibc is not promised
to run on older Debian. On either distribution, `cargo build --locked` (debug)
and `cargo build --locked --release` (release) still work after dependency setup;
these put the executable under `target/debug` or `target/release` respectively.

#### One-command portable Windows release (Debian **or** Windows)

This downloads the compiler, pinned Rust toolchain, Windows GTK4/SDL2/codec
libraries and intro player, builds the locked client, and assembles **EXE + DLLs +
GTK runtime data + licenses**. It uses the same pinned Linux/MinGW container on
both hosts; no host Rust, Visual Studio, MSYS2, GTK or SDL installation is needed.
It does not change your Linux build configuration.

From a checkout on **Debian/Ubuntu**:

```bash
bash build/windows/build.sh          # x64; default
bash build/windows/build.sh x86      # optional 32-bit package
```

If Docker is missing, the script installs Debian's `docker.io` using APT (root or
sudo required), and starts its service. With Docker already available it needs
only permission to use the daemon; it can use sudo without adding your user to
the docker group. Docker access is effectively root access. On non-systemd hosts,
start the Docker daemon yourself. Other Linux distributions can use the same
command after installing Docker Engine themselves.

On **Windows 10/11 x64**, from PowerShell:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build\windows\build.ps1
# Optional 32-bit target:
powershell -NoProfile -ExecutionPolicy Bypass -File .\build\windows\build.ps1 -Architecture x86
```

If Docker is missing, the Windows script installs Docker Desktop through
`winget`, or downloads its official installer and verifies Windows Authenticode
and Docker's publisher when winget is absent. It accepts Docker's installer
license terms (review them before running). Its first installation may require administrator approval, enabling WSL2/hardware
virtualization and a reboot. Start Docker Desktop in **Linux containers** mode,
reopen PowerShell, and rerun the same command. Those OS/virtualization steps
cannot safely be hidden by a build script. Docker Desktop's own licensing applies.
The execution-policy flag above applies only to that PowerShell process.

Outputs under **`dist/windows-x64/`** (or `dist/windows-x86/`):

- `ctp-client-windows-x64.zip`: extract all files and run **`launch.cmd`**.
  Includes `bin/ctp-client.exe`, dependency DLLs, GTK resources, and LGPL-only
  shared FFmpeg/`ffplay` for AVI/Indeo5 intros. Do not extract just the EXE.
- `ctp-client-windows-x64-sources.zip`: corresponding native source RPMs with
  build specs/patches, FFmpeg source, Rust dependencies, and client/build source.
  Keep available alongside redistributed releases; dependency licenses apply.
- `.sha256` files for both archives. `build-manifest.json` inside the runtime ZIP
  records target, native package versions, revision and runtime file hashes.

The runtime package requires **no compiler, MSYS2, Visual C++ runtime installer,
VLC or separately installed GTK/SDL**. It still needs a legally installed CTP2
asset directory and an Open CTP Server for gameplay. **No copyrighted game assets
or proprietary fonts are downloaded/copied.** Windows system fonts are used.

Reproducible inputs: pinned Fedora image digest and frozen Fedora43 release
repository (RPM signatures checked; no rolling updates), Rust1.86.0,
checksum-verified rustup1.28.2/FFmpeg7.1.1, and `Cargo.lock`. ZIP paths/order/times
are normalized; this is **not a byte-identical build guarantee**. Refresh pins
as a reviewed security update, not by silently following `latest`/rolling repos.
Network access is required on a cold build; allow several GB of Docker disk and
at least 4GB RAM. Builds default to two jobs; set `CTP_BUILD_JOBS=1` for lower
memory. Source mounts are read-only and output/compiler state uses a disposable
volume; Docker image layers cache downloaded toolchains. Remove
`ctp-client-windows:x64` / `:x86` images and Docker build cache for a fully cold
rebuild. No existing `target/`, vcpkg installation or host native packages are used.

**CI:** on an x64 Linux runner with Docker, use the same Bash command and publish
`dist/windows-x64/*` as artifacts (including sources/checksums). No interactive
setup is needed when Docker is already running. Windows runners need Docker's
Linux-container backend; typical hosted Windows runners do not provide it, so
prefer a Linux runner or a self-hosted Windows Docker Desktop runner. Dependency
inspection fails the build for unresolved non-OS DLLs or wrong PE architecture,
including runtime-loaded GTK modules. Native Windows launch/graphics/audio
certification remains a separate acceptance step; see [PLAN.md](PLAN.md).

Fileless packaging tests: `python3 -B -m unittest discover -s build/windows -p 'test_*.py'`.
The scripts live outside the protected repository `scripts/` directory.

#### Alternative native Windows development (x86 and x64, MSVC)

Use an **x64 Windows build machine** with Visual Studio 2022 Build Tools, the
**Desktop development with C++** workload (including x86/x64 tools and Windows
SDK), Git, rustup's MSVC toolchain, CMake and Ninja on PATH. Open a VS Developer
PowerShell, then install [vcpkg](https://learn.microsoft.com/vcpkg/get_started/get-started):

```powershell
# Choose an external tools directory; do not clone into a game installation.
git clone https://github.com/microsoft/vcpkg.git C:\tools\vcpkg
git -C C:\tools\vcpkg checkout 3fe6a86676ece0b3db82b431f1f3c7de601202a4
& C:\tools\vcpkg\bootstrap-vcpkg.bat -disableMetrics
$env:VCPKG_ROOT = 'C:\tools\vcpkg'

rustup toolchain install stable-msvc
rustup default stable-msvc
rustup target add i686-pc-windows-msvc x86_64-pc-windows-msvc
cargo install cargo-make --locked

# Run these from this repository, not the vcpkg checkout.
cargo make --makefile Makefile.platforms.toml build-x86-windows
cargo make --makefile Makefile.platforms.toml build-x64-windows
# Or build both, inheriting the original aggregate task:
cargo make --makefile Makefile.platforms.toml build-all-windows
```

The committed **`vcpkg.json`** pins GTK4 (`gtk` port), SDL2 and all enabled SDL
companions, including PNG/JPEG images and MP3/Ogg music. The tasks first install
matching **`x86-windows`** or **`x64-windows`** dynamic MSVC libraries into ignored
`vcpkg_installed/`; host `pkgconf.exe` is always x64. Each build receives only its
architecture's native search paths. Do not mix MSYS2/MinGW libraries with MSVC,
or x64 libraries with an x86 executable. Merely installing Rust targets does
**not** install these native libraries or enable Linux-to-MSVC cross-compilation.

Executables:

- x86: `target/i686-pc-windows-msvc/release/ctp-client.exe`
- x64: `target/x86_64-pc-windows-msvc/release/ctp-client.exe`

For a development launch from PowerShell, use the matching DLL directory, e.g.:

```powershell
$env:PATH = "$PWD\vcpkg_installed\x86-windows\bin;$env:PATH"
& .\target\i686-pc-windows-msvc\release\ctp-client.exe
```

For x64 substitute `x64-windows` and `x86_64-pc-windows-msvc`; use a fresh shell
when changing architectures. A release package also needs the matching native
DLLs, GTK runtime resources (schemas/loaders/icons as needed), and Visual C++
runtime under their respective licenses. An `.exe` alone is not a standalone
package. No game assets or proprietary fonts are downloaded/bundled by builds.
Native Windows build/runtime validation requires Windows; see [PLAN.md](PLAN.md)
for actual verification evidence rather than assuming cross-platform certification.

#### Runtime services (Linux and Windows)

Intro movies currently launch **`ffplay`** (from FFmpeg), falling back to **VLC**;
install one separately and put it on PATH. This is not a build-time FFmpeg C API
dependency. On Linux, native file selection also needs a session D-Bus and an
appropriate XDG desktop portal backend (e.g. `xdg-desktop-portal` and
`xdg-desktop-portal-gtk`). These are runtime services, not replacements for GTK4
and SDL development packages. Fonts are covered [above](#fonts).

The original `cargo make build-x86-windows`, `build-x64-windows`,
`build-all-windows`, `build-x64-linux` and `build-all-linux` tasks remain in
`Makefile.toml` for already-configured environments. The original Linux aggregate
also builds i686 and needs a complete separate 32-bit GTK/SDL sysroot; neither
`multilib-devel` nor `gcc-multilib` alone supplies that. Prefer the distribution
commands above for native x64. Do not use `build-cross-all` without complete
target-specific native sysroots/linkers.

### Testing

```bash
# Run all tests
cargo test

# Run tests with logging
RUST_LOG=debug cargo test
```

### Gameplay screenshots

See [CTP2 rendering and screenshot checks](GAMEPLAY_SNAPSHOTS.md) for offline previews, F12 live capture, synthetic-scene caveats, original-source references, and remaining server/UI limitations. Tests keep screenshots in memory; only explicit diagnostic commands write PNG files.

### Linting

This project uses extremely strict linting rules to ensure code quality:

```bash
# Run linting
cargo make lint

# Run linting and fix auto-fixable issues
cargo make lint-fix
```

## License

This project is licensed under the Unlicense - see the [LICENSE](LICENSE) file for details.

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Ensure all tests pass and linting is clean
5. Submit a pull request

## Support

For support and questions, please open an issue on the GitHub repository.
