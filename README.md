<h1 align="center">QT-shell</h1>

<p align="center">
  <strong>A fast, native terminal emulator for Linux.</strong><br>
  Tabs, recursive split panes, independent shells, true-color text and a keyboard-first
  workflow — in one lightweight window.
</p>

<p align="center">
  <a href="https://github.com/DeepArnav1102/rust-terminal/actions/workflows/ci.yml">
    <img src="https://github.com/DeepArnav1102/rust-terminal/actions/workflows/ci.yml/badge.svg" alt="CI status">
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-MIT-orange.svg" alt="MIT license">
  </a>
  <img src="https://img.shields.io/badge/rust-1.89%2B-orange.svg" alt="Rust 1.89+">
  <img src="https://img.shields.io/badge/platform-Linux-blue.svg" alt="Linux">
</p>

<p align="center">
  <img src="docs/screenshot.png" alt="QT-shell startup screen with an orange block-letter logo above the shell prompt" width="732">
</p>

## Highlights

- **Tabs and recursive splits.** Divide the focused pane horizontally or vertically,
  then divide the result again. Each tab keeps its own layout and focused pane.
- **A real shell in every pane.** Every pane owns a PTY, a shell process, terminal state,
  selection and up to 2,000 rows of scrollback.
- **Keyboard-first pane movement.** Press **Alt+Arrow** to move focus across the nearest
  divider in the current tab.
- **True-color terminal rendering.** Standard, bright, 256-color and 24-bit RGB output,
  plus bold, italic, underline, inverse and dim attributes.
- **Selection and clipboard.** Drag to select, copy with **Ctrl+Shift+C**, paste with
  **Ctrl+Shift+V**, and scroll with the wheel or keyboard.
- **Comfortable appearance.** Four window themes and runtime zoom from 8 to 48 pixels,
  all applied across every tab and pane.
- **Small native stack.** Rust, `winit`, `softbuffer`, `cosmic-text` and `nc-parser`.
  CPU rendering means no GPU or graphics toolkit requirement.
- **Startup banner.** The first shell opens with an upright, orange-gradient **QT-shell**
  wordmark. Narrow windows show a compact version, and `-e` opens without a banner.

## Requirements

- Linux x86-64. Other platforms are currently untested.
- X11 or Wayland.
- Rust 1.89 or newer.
- A native C toolchain/linker, `pkg-config`, a monospace font and the usual X11/Wayland
  development headers.

On Ubuntu or Debian:

```sh
sudo apt install build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 \
  libwayland-dev libx11-dev fonts-dejavu-core
```

Install Rust with [rustup](https://rustup.rs/) if it is not already available.

## Build from source

```sh
git clone https://github.com/DeepArnav1102/rust-terminal.git qt-shell
cd qt-shell
cargo build --release --locked
./target/release/qt-shell
```

For development, `cargo run --locked` builds and launches the debug binary.

## Usage

QT-shell starts your default shell in the current directory. To launch a specific program
instead, pass it after `-e`:

```sh
qt-shell -e /bin/bash --noprofile --norc
qt-shell -e python3
```

`-e` applies to the first pane only. New tabs and panes always start a fresh shell.

### Keyboard shortcuts

| Action | Binding |
| --- | --- |
| New tab | Ctrl+Shift+T |
| Close focused pane | Ctrl+Shift+W |
| Previous / next tab | Ctrl+PageUp / Ctrl+PageDown |
| Focus pane left / right / above / below | Alt+← / Alt+→ / Alt+↑ / Alt+↓ |
| Select text | Left mouse drag |
| Copy selection / paste | Ctrl+Shift+C / Ctrl+Shift+V |
| Zoom in / out | Shift+`+` / Shift+`-` |
| Scroll older / newer output | Mouse wheel or Shift+PageUp / Shift+PageDown |
| Jump to oldest / newest output | Shift+Home / Shift+End |
| Return to the live prompt | Type any key |
| Interrupt / end input | Ctrl+C / Ctrl+D (handled by the child) |

On US keyboards the zoom shortcuts use Shift+= and Shift+-. Paste a literal `+` or `_`
when you need those characters.

### Tabs and panes

Open **Terminal** in the top bar to create a new tab, split horizontally (top and
bottom), split vertically (left and right), or close the focused pane. The colored line
under the top bar marks the active pane. Click a tab to return to its layout.

Closing the last pane in a tab closes that tab. Closing the last shell exits QT-shell.

### Scrolling and selection

Each pane keeps its own scrollback. Typing returns that pane to the live prompt.
Alternate-screen programs such as pagers and editors keep their own screen without
history. Bracketed paste is supported when the running program enables it.

## Configuration

Settings are read from the environment at launch:

| Variable | Default | Description |
| --- | --- | --- |
| `RT_FONT_SIZE` | `15` | Font size in physical pixels (8–48) |
| `RT_PADDING` | `6` | Padding around each pane in pixels (0–64) |
| `RT_FOREGROUND` | `e7eaf0` | Default text color, six hex digits |
| `RT_BACKGROUND` | `12151b` | Default background color, six hex digits |

```sh
RT_FONT_SIZE=18 RT_PADDING=10 RT_BACKGROUND=101820 qt-shell
```

Choose **Theme** in the top bar to switch between Default, Midnight, Forest and Paper.
Default restores the colors supplied by the environment. Press **Escape** or click
outside a menu to dismiss it.

## Install as a desktop application

Build a relocatable archive from the repository root:

```sh
cargo build --release --locked
sh packaging/linux.sh
mkdir -p "$HOME/.local"
tar -xzf "target/qt-shell-linux-$(uname -m).tar.gz" -C "$HOME/.local"
```

Make sure `~/.local/bin` is on the desktop session's `PATH`. The archive installs:

- `bin/qt-shell`
- `share/applications/qt-shell.desktop`
- `share/doc/qt-shell/` with the README, implementation notes and MIT license

Remove those files to uninstall. Build on the target machine if its system libraries
differ from the machine that produced the archive.

## Architecture

QT-shell separates terminal semantics from the native window:

| Path | Responsibility |
| --- | --- |
| `src/terminal/` | ANSI/VT parser integration, screen state, scrollback and cells |
| `src/workspace.rs` | Tabs, split-tree layout, PTY sessions and pane focus |
| `src/renderer.rs` | CPU framebuffer, glyph painting, colors and cursor |
| `src/renderer/menu.rs` | Top bar, tabs and dropdown menus |
| `src/app.rs` | Window events, keyboard, clipboard and redraw scheduling |
| `src/theme.rs` | Geometry, palette and launch configuration |
| `src/branding.rs` | Orange launch wordmark |

The `qt-shell` binary owns the window and PTY I/O. The library crate exposes the
terminal state machine so integration tests can feed byte streams without a display or
child process. Each pane uses one blocking reader and one blocking writer thread, keeping
PTY work off the window event loop. See [DECISIONS.md](DECISIONS.md) for the detailed
design record, trade-offs and known edge cases.

## Testing

```sh
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The test suite uses a real system font and, on Unix, `/bin/sh` and `stty`; it does not
need a display. With a desktop and Python 3, this opens a window, exercises terminal
replies through a real PTY and exits:

```sh
cargo run --locked -- -e python3 tests/pty_smoke.py
```

CI runs the same checks on Ubuntu, validates the desktop entry, builds a release archive
and exercises the packaged binary under Xvfb.

## Compatibility

QT-shell implements a practical subset of xterm:

- Incremental UTF-8, common wide characters and combining marks
- Cursor addressing and visibility, erase/edit operations and scrolling margins
- Delayed wrap, alternate screens and common terminal replies
- Standard, bright, 256-color and RGB colors
- Styling, modified keys, function keys and application cursor mode
- `TERM=xterm-256color` and `COLORTERM=truecolor` compatibility hints

Narrowing a pane clips long rows without reflow. Font fallback depends on installed
fonts. Complex emoji, bidirectional layout, mouse reporting, custom tab stops, graphics,
OSC titles/links/clipboard and extended key protocols are not supported. See
[DECISIONS.md](DECISIONS.md) for the current limits and priorities.

## Contributing

Contributions are welcome. For a change:

1. Fork the repository and create a focused branch.
2. Keep the existing module boundaries and add tests for behavior changes.
3. Run `cargo fmt --all`, `cargo clippy --locked --all-targets -- -D warnings` and
   `cargo test --locked`.
4. Open a pull request describing the problem, the approach and any user-visible limits.

Bug reports and feature requests are best filed as GitHub issues with the desktop
environment, distribution and a minimal reproduction.

## License

Released under the [MIT License](LICENSE). Copyright © 2026 Arnav Deep.

QT-shell is an independent project and is not affiliated with The Qt Company.

## Acknowledgements

QT-shell stands on excellent open-source work:

- [`nc-parser`](https://crates.io/crates/nc-parser) for ANSI/VT parsing
- [`cosmic-text`](https://crates.io/crates/cosmic-text) for text shaping and rasterization
- [`softbuffer`](https://crates.io/crates/softbuffer) for CPU framebuffer presentation
- [`portable-pty`](https://crates.io/crates/portable-pty) for cross-platform PTYs
- [`winit`](https://crates.io/crates/winit) for native windowing
- [`arboard`](https://crates.io/crates/arboard) for clipboard access
