# Rust Terminal Project Plan

> Historical assessment of the prototype. For the implemented terminal, see
> [README.md](README.md) and the [decision record](DECISIONS.md).

## Current standing

**Assessment: early functional prototype / rendering proof of concept.**

The project currently opens a `winit` window, creates a `softbuffer` framebuffer, renders a fixed 80×24 character grid with `cosmic-text`, and accepts a small set of keyboard actions. The recent changes improved cell sizing, monospace rendering, cursor drawing, and avoided resetting text layout when the screen is unchanged.

It is not yet a terminal emulator: there is no shell or PTY, no terminal escape-sequence parser, no process output, and no scrolling or terminal state model beyond individual characters in a fixed screen.

## Evidence from the repository

- Small Rust 2024 binary crate with three runtime dependencies: `winit`, `softbuffer`, and `cosmic-text`.
- Main modules are separated into application/event handling, rendering, text layout, window creation, and terminal data structures.
- `Screen` stores cells and has a dirty flag; `Cursor` stores position and blink visibility.
- `App` handles close, resize, redraw, text input, Backspace, Enter, and horizontal cursor movement.
- No README, automated tests, CI configuration, terminal backend, configuration system, or error abstraction is present.
- The working tree already contains user modifications in `src/app.rs`, `src/renderer.rs`, `src/terminal/screen.rs`, and `src/text.rs`; these were preserved.

## Strengths

1. The codebase is small and easy to navigate.
2. Rendering responsibilities are reasonably isolated from the event loop.
3. The dirty flag is a good foundation for efficient updates.
4. Cursor blinking and redraw scheduling are already modeled explicitly.
5. Bounds checks in `Screen` and framebuffer drawing prevent common out-of-range access.

## Main gaps and risks

### P0 — Make it a real terminal interaction loop

- Add a PTY backend and child-process lifecycle, initially launching the user's default shell.
- Read process output asynchronously and send keyboard input back to the PTY.
- Keep process I/O out of the UI event handler; use channels or a dedicated I/O task/thread.
- Decide how process exit, restart, and error messages should be presented.

### P0 — Introduce a terminal state/parser layer

- Separate terminal commands from raw screen mutations.
- Implement an incremental ANSI/VT parser for printable text, carriage return, line feed, backspace, cursor movement, erase, and basic SGR colors.
- Add scrollback and scrolling when output reaches the bottom row.
- Track cursor position and line state in one terminal model instead of modifying `Screen` directly from `App`.

### P1 — Correct geometry and input behavior

- Derive the screen dimensions from the drawable window size and cell metrics instead of always using 80×24.
- Recalculate rows/columns on resize and notify the PTY of the new size.
- Handle multi-character `event.text` values rather than only the first character.
- Define behavior for wide Unicode characters, combining marks, tabs, control characters, line wrapping, and input at the last column.
- Make Backspace, Enter, and arrow behavior follow terminal conventions, including line boundaries and application modes where relevant.

### P1 — Improve rendering architecture

- Centralize font size, cell metrics, colors, and padding in a configuration/theme object.
- Render cell attributes (foreground/background colors, style flags, selection, hyperlinks later) rather than rendering one white text buffer on black.
- Consider dirty rows or dirty regions once the terminal model exists; a single global dirty flag is sufficient for now but does not scale.
- Handle minimized/zero-sized surfaces and recoverable surface errors without panicking.

### P2 — Engineering quality

- Add unit tests for screen indexing, dirty tracking, cursor movement, wrapping, scrollback, and parser sequences.
- Add integration tests for byte streams sent through the parser and resulting terminal state.
- Add a README with build/run instructions, supported platforms, current limitations, and roadmap.
- Replace user-facing `unwrap()` calls with useful error propagation or controlled logging.
- Add formatting/lint/test checks in CI and pin a minimum supported Rust version if portability matters.

## Recommended next implementation

Implement the terminal model and parser before adding more keybindings or visual features. A useful first milestone is:

1. Create a `Terminal` type owning the screen, cursor, modes, and scrollback.
2. Create a parser API such as `Terminal::write_output(&[u8])` that accepts partial chunks.
3. Support printable UTF-8 text plus `\r`, `\n`, backspace, tab, and a small set of CSI cursor/erase sequences.
4. Move current keyboard editing logic behind a `Terminal::handle_key(...)` API.
5. Add focused unit tests for each behavior.

This creates the correct boundary for PTY integration: PTY bytes go into the parser, and user actions go into the terminal input API. The renderer then consumes terminal state without owning terminal semantics.

## Suggested roadmap

### Milestone 1 — Stable core model

- Refactor `App` so it coordinates `Terminal`, `Renderer`, and input/output plumbing.
- Add geometry calculation and resize-aware screen dimensions.
- Add tests and basic documentation.

### Milestone 2 — ANSI terminal behavior

- Add incremental parser, cursor movement, erase commands, wrapping, scrolling, and basic colors.
- Add a deterministic parser test corpus.

### Milestone 3 — PTY shell session

- Start a shell in a PTY, stream output to the terminal model, and forward keyboard input.
- Propagate window resize to the PTY.
- Handle child exit and shutdown cleanly.

### Milestone 4 — Usability and performance

- Improve font/theme configuration, selection and clipboard support, scrollback navigation, and efficient dirty-region rendering.
- Add platform-specific packaging and CI coverage.

## Definition of done for the next milestone

- `cargo fmt --check`, `cargo check`, and `cargo test` pass.
- Terminal model behavior is covered by unit tests without requiring a GUI.
- A parser test can feed output in multiple chunks and produce the same final state as one chunk.
- Window resizing updates rows/columns consistently.
- The UI event handler no longer directly edits individual screen cells.
- The next milestone's limitations are documented in the README.

## Verification notes

`cargo metadata --no-deps` and `git diff --check` pass for the current repository. Formatting also passes. Full build/test verification should be rerun in an environment where the Cargo build-directory lock is available; the initial concurrent Cargo commands were blocked waiting on that lock.
