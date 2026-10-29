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
- **Cross-platform Compatibility**: Works on Windows, macOS, and Linux
- **High Performance**: Built with Rust for optimal performance
- **Memory Safety**: Leverages Rust's safety guarantees
- **Accessible Intro Video Controls**: Skip the opening cinematic instantly using keyboard, mouse, or controller input

## Installation

```bash
# Clone the repository
git clone https://github.com/user/ctp-client.git
cd ctp-client

# Build the project
cargo build --release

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

- Rust 1.70.0 or later
- Cargo

### Building

```bash
# Debug build
cargo build

# Release build
cargo build --release
```

More build types are in `Makefile.toml`.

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
cargo clippy --fix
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
