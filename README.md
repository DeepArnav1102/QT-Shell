# Rust Terminal

A single-window terminal emulator for Linux desktops. It runs a real shell in a
pseudoterminal (PTY), interprets ANSI/VT output with [`nc-parser`](https://crates.io/crates/nc-parser),
and renders styled, selectable text with cosmic-text and softbuffer.

## Build and run

Use current stable Rust (declared minimum 1.89), a native compiler/linker, a monospace font
and an X11 or Wayland desktop. Linux x86-64 is the supported target. Other platforms are
untested. On Ubuntu, install `build-essential pkg-config libxkbcommon-dev libwayland-dev
libx11-dev libxkbcommon-x11-0 fonts-dejavu-core` and Rust via rustup.

```sh
cargo run --locked
# Or launch a specific program, passing arguments directly:
cargo run --locked -- -e /bin/bash --noprofile --norc
```

The default is your login shell in the launching directory. `-e` applies to the first
pane only. Start from another terminal to see diagnostics.
For an optimized build use `cargo build --release --locked` followed by
`target/release/rust-terminal`.

## Tabs and split panes

Open **Terminal** in the top bar to create a **New tab**, **Split horizontally**
(top and bottom), or **Split vertically** (left and right). A split divides the
focused pane, so you can combine the two directions. Click a pane to focus it;
the colored line marks the active pane. Click a tab to return to its layout.

Each pane runs an independent shell with its own scrollback. Use **Terminal →
Close pane** or type `exit` to close one. The last pane in a tab closes that tab,
and the last shell closes the window. Zoom and appearance apply across the window.

## Controls

| Action | Binding |
| --- | --- |
| New tab / close focused pane | Ctrl+Shift+T / Ctrl+Shift+W |
| Previous / next tab | Ctrl+PageUp / Ctrl+PageDown |
| Select visible text | Left mouse drag |
| Copy selection / paste text | Ctrl+Shift+C / Ctrl+Shift+V |
| Zoom in / out (1 px per step, 8–48 px) | Shift + `+` / Shift + `-` |
| Read older / newer output | Mouse wheel or Shift+PageUp / Shift+PageDown |
| Oldest / newest output | Shift+Home / Shift+End |
| Return to the live prompt | Type a key |
| Interrupt / end shell input | Ctrl+C / Ctrl+D (handled by the child) |

Zoom resizes the grid inside the current window. On US keyboards these shortcuts use
Shift+= and Shift+-, so paste literal `+` and `_` when needed.

History holds 2,000 rows; alternate-screen programs have separate contents without history.
Applications can enable bracketed paste. Otherwise pasted newlines act like Enter. A Wayland
compositor without data-control may need XWayland for clipboard access.

## Appearance

Use the top bar to change the current session:

- **Theme** selects a background style: Default, Midnight, Forest or Paper.
- **Color scheme** changes plain text, the background and the 16 ANSI colors,
  including existing output. Choose Classic, Nord, Dracula or Daylight.
  Default with Classic restores your launch colors. Explicit RGB colors and
  indexed colors 16–255 keep their values.

Press Escape or click outside a menu to dismiss it.

Settings are read at launch. `RT_FONT_SIZE` is in physical pixels (default 15, range 8–48),
`RT_PADDING` is the border on each side (default 6, range 0–64), and `RT_FOREGROUND` and
`RT_BACKGROUND` take six hex digits (defaults `e7eaf0` and `12151b`).

```sh
RT_FONT_SIZE=18 RT_PADDING=10 RT_BACKGROUND=101820 cargo run --locked
```

## Linux package

From the project root, with GNU coreutils and tar:

```sh
cargo build --release --locked
sh packaging/linux.sh
mkdir -p "$HOME/.local"
tar -xzf "target/rust-terminal-linux-$(uname -m).tar.gz" -C "$HOME/.local"
```

Include `~/.local/bin` in the desktop session's `PATH`. The archive installs
`bin/rust-terminal`, `share/applications/rust-terminal.desktop` and documentation under
`share/doc/rust-terminal/`. Remove these to uninstall. Build on your target system if its
system libraries differ from those on the machine producing the archive.

## Compatibility and next steps

Supports incremental UTF-8, basic wide characters and combining marks, cursor addressing
and visibility, erase/edit operations, scrolling margins, delayed wrap, alternate buffers,
common terminal replies, standard/bright/256/RGB colors, styling, modified keys, function
keys and application cursor mode. `TERM=xterm-256color` is a compatibility setting.

This is a subset of xterm. Narrowing the grid clips long rows without reflow. Font fallback
depends on installed fonts. Complex emoji, bidirectional layout, mouse reporting, custom tab
stops, graphics, OSC titles/links/clipboard, extended key protocols and text blink are
unsupported. The next priorities are resize reflow, full grapheme handling and more editor
compatibility tests. See [DECISIONS.md](DECISIONS.md) for architecture, costs and edge cases.
[`PROJECT_PLAN.md`](PROJECT_PLAN.md) preserves the original prototype assessment.

## Verify

```sh
cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Tests use a real system font and, on Unix, `/bin/sh` and `stty`. They do not require a display.
With a desktop and Python 3, `cargo run --locked -- -e python3 tests/pty_smoke.py` opens
a window, checks terminal replies through the PTY and exits. CI runs it under Xvfb.
For a quick interactive check, run `stty size` before and after resizing, `seq 3000` to
exercise scrollback, `printf '\033[1;31mred\033[0m normal\n'` for attributes, then `exit`.
