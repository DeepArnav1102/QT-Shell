# QT-shell — implementation record

`PROJECT_PLAN.md` is the original assessment and scope. This file records the implementation,
the reasons for it, alternatives and the limits that affect users or future changes.

## Starting point

The supplied checkout was read-only to the development account, including its Git index.
The writable checkout copies the original history, local configuration, source, lockfile and
uncommitted prototype, excluding generated `target/`. The baseline commit separates the
pre-existing keyboard, text and dirty-state work from the new features. No remote push is needed.

## Terminal state and byte stream

- A library owns terminal semantics; the binary owns native windows and I/O. Integration tests
  can drive the same API with byte slices, without a display or child. Input is not a reliable
  description of output: for example, a shell can turn echo off or redraw its whole prompt.
- `nc-parser` 0.1.1 is the ANSI/ASCII sequence parser. Keep a `Parser` across reads, consume its
  structured `Event`s, interpret `CsiAction`s and apply `Style::apply_sgr_slice`. Use raw
  `Unknown` parameters for VPA (`CSI d`). The crate's fixed `Screen` lacks resize, scrollback
  and wide-cell ownership. A second synchronized screen or replaying past output on resize
  would lose state or grow indefinitely, so only our `Screen` stores cells.
- Default parser limits bound incomplete CSI, OSC and DCS data. Leave 8-bit C1 disabled:
  continuation bytes in UTF-8 can look like controls. Decode printable byte runs after parsing,
  retaining incomplete UTF-8 tails across reads. Invalid bytes or an interrupted code point
  produce replacement characters. OSC/DCS and unsupported actions have no side effects;
  in particular child output never writes the clipboard. Status, cursor position, device
  attributes and character-size queries return bytes to the caller, separate from text.
- Convert one-based protocol positions once, clamp at the grid edges, treat a zero movement
  count as one and use half-open edit ranges internally. LF keeps the column, CR resets it,
  BS moves without erasing, tabs advance to multiples of eight. Defer wrapping until the next
  printable character, so a full-width line followed by CR/LF advances only once.
- `unicode-width` decides scalar width. `SmolStr` keeps common cell strings inline. A wide
  glyph has one owner plus an empty continuation; editing across that boundary clears the
  pair. A one-column grid substitutes U+FFFD. Zero-width marks attach to the preceding cell
  on the same row, capped around 64 bytes to bound pathological runs. This handles common
  combining accents, not full grapheme segmentation, emoji ZWJ clusters or bidi layout.
- Share rows via single-threaded `Rc` and clone on mutation. This lets a renderer keep cheap
  snapshots and avoids moving entire cells on scroll; a changed shared row costs one clone.
  A deque holds at most 2,000 full-screen history rows, in memory only. History memory grows
  with column count. Partial margin scrolls and alternate-screen output stay out of primary
  history. When reading older output, increase the offset as lines arrive to keep the view
  stable until eviction. CSI 3 J clears history separately from the visible screen.
- Alternate modes 47/1047/1049 share one fresh temporary screen. Switching back restores
  primary contents and cursor. This deliberately simplifies differences in DEC buffer retention.
  Resize both screens, reset margins, preserve the cursor row by scrolling when necessary,
  pad/truncate lines and reset soft-wrap markers on width changes. No paragraph reflow:
  narrowing can discard right-hand text, but fixed-position TUIs retain row coordinates.
  Resizing history is linear in stored cells. Repeated-character expansion is capped at a grid.
- `tests/streams.rs` checks every two-way split of a mixed stream against concrete rows,
  styles, cursor and reply, plus invalid bytes, scrolling, resize and edits. Comparing chunks
  alone could pass even if both parses were equally wrong.

## Geometry and rendering

- Keep winit, softbuffer and cosmic-text. They already handle native events, CPU presentation
  and system font discovery. No GPU requirement. Request an initial 80×24 interior; derive
  live dimensions by subtracting the 36 px menu bar and both padding edges, then dividing
  by the cell pitch. The menu is drawn over the final frame; it never enters PTY output,
  selection or scrollback. Menu labels use a separate, fixed-size text buffer.
  Use physical pixels throughout. Round down to whole cells and clamp at one and the PTY
  `u16` ceiling. Skip zero-sized resize and presentation while minimized. A failed frame
  logs the error and retries on a later redraw; window/surface creation errors reach `main`.
- `Theme` centralizes the original 15 px, 9×22 default, padding, default colors and palette.
  The launch environment supplies defaults; menu changes are per session. Switching colors
  invalidates cached rows so existing output is recolored. Zoom also resets glyph masks,
  recomputes the grid and sends the new dimensions to the PTY. Font size is bounded
  to 8–48 px and padding to 0–64. Choose the system monospace face with fallback. Fixed
  3:5 width and 3:2 height relative to font size keep geometry deterministic; they can clip
  unusually large bearings. No automatic DPI scaling. Each theme sets the default
  foreground and background. The first 16 ANSI colors are fixed; indexed colors
  16–255 follow the xterm cube and grey ramp.
- Shape each occupied cell independently with advanced shaping. This keeps marks with their
  base and prevents ligatures or fallback widths displacing later columns. Cache alpha masks
  by text, bold and italic, tint at paint time, and reset at 1,024 entries instead of maintaining
  an LRU. Trade-offs: cold misses for diverse scripts, monochrome emoji, no cross-cell shaping.
  Backgrounds include spaces; inverse precedes dimming. Draw decorations separately. Exotic
  underline styles use straight lines; blinking text is static. Erasing retains background only.
- Keep a CPU image and previous row references. Repaint only rows whose identity changed,
  then copy the image to each acquired surface and overlay the cursor. This costs an extra
  four bytes per pixel plus a full-frame copy, but works regardless of swapchain buffer age.
  Cursor blink never reshapes text or invalidates cells. Same-content rewrites can still dirty
  a row. Tests exercise row identity, grid rounding, colors and real headless glyph painting.
- Draw common block characters and straight box strokes to cell edges to avoid gaps from
  font bearings. Ignore private keyboard setup sequences rather than interpreting their
  parameters as text styling. Discard APC graphics probes so they cannot overwrite the
  shell prompt before alternate-screen entry.
- Feed the launch banner straight into the first pane's terminal state before the event
  loop can consume shell output, so it appears above the first prompt without entering the
  PTY input stream. Upright block letters use a 24-bit orange gradient. At 24–67 columns
  the banner switches to a single line. Smaller windows and `-e` launches skip it.
- DEC synchronized updates (mode 2026) defer presentation while the child is sending a
  frame across multiple PTY reads. Keep answering queries and resume painting after
  150 ms if the closing marker is missing.

## Shell, PTY and input

- Each tab stores its focused pane and a tree of equal horizontal or vertical splits.
  Recompute pane rectangles on resize, zoom and layout changes. Use those same bounds
  for PTY geometry, hit testing, directional focus and clipped rendering. Alt+Arrow
  moves across a shared divider in a split tab; in a single pane it goes to the child.
  The renderer caches only the active tab and invalidates row snapshots when the
  layout changes.
- Use `portable-pty` instead of pipes (no controlling terminal or line discipline) or a
  hand-written fork/ioctl layer. Each new pane's PTY launches the platform default program
  in the caller's working directory. On Unix it checks `$SHELL`, the account entry, then
  `/bin/sh`. `-e` passes an executable and argv directly to the initial pane only.
  Set `TERM=xterm-256color` for common terminfo availability and `COLORTERM=truecolor`
  for RGB; these are compatibility hints, not full xterm conformance. Report the cell grid
  and interior pixel dimensions, not the padded window, at creation and on grid changes.
- Per pane, one blocking reader and one blocking writer keep reads, writes and resize off winit's
  event thread without an async runtime. A bounded 16 × 8 KiB output queue applies backpressure
  to fast children. Each enqueue posts one lightweight event to wake winit, including when
  idle. Stable pane IDs route events even for hidden tabs; stale events are ignored.
  Only the UI mutates the terminal. Input and protocol responses share a FIFO with
  resize, preserving ordering. A nonblocking send drops and logs overflow after 256 queued
  requests rather than freezing the window if the child stops reading. A blocked paste
  can delay a resize. Renderer and window failures are independent of the I/O workers.
- Drop the parent slave immediately so EOF is observable. The reader wakes the UI at EOF;
  `try_wait` before sleep also detects exit when a descendant inherited the slave. A 500 ms
  blink timer bounds idle checks. Exit collapses a split or closes an empty tab. The last
  child's status determines the window's exit status. On close, session drop requests
  termination and reaps the direct child. Do not join a reader blocked on an inherited
  descriptor; detached descendants aren't managed. A Unix test runs a real shell and
  verifies a TTY, input, `stty size` after resize and a nonzero child status.
- Only PTY output edits cells. Send CR for Enter, DEL for Backspace, and use `nc-parser`'s
  `encode_key` for named keys, modifiers and F1–F12. Switch unmodified cursor keys to SS3
  in application mode. Handle ASCII Ctrl combinations and Alt prefixes separately so complete
  UTF-8 commits and multi-character events survive. IME commits are sent, preedit is not drawn.
  Synthetic presses are ignored; OS key repeats work. Cursor blink is independent of DEC
  visibility and resets on local input. Application keypad and extended key protocols are absent.

## Scrollback, selection and clipboard

- Reserve Shift+PageUp/PageDown (one row overlap) and Shift+Home/End on the main screen.
  Wheel notches move three rows; accumulate fractional trackpad motion. Hide the cursor
  in history and return to live output on input. The alternate screen has no history and
  receives paging keys. Mouse reporting to applications is outside this release.
- A drag selects an inclusive linear range in the visible viewport, in either direction.
  Invert the selected pixels after composition. Expand partial wide cells, omit continuation
  text, join soft wraps, and trim trailing space padding on hard breaks. Real trailing spaces
  there are indistinguishable from padding. Clear on grid changes, local input, scrolling or
  replacement of selected rows. No cross-viewport autoscroll or rectangular selection.
- Ctrl+Shift+C/V leaves Ctrl+C available to terminal programs. Keep a lazily opened `arboard`
  instance alive for clipboard ownership; enable Wayland data-control and disable image codecs.
  Clipboard calls are synchronous and can briefly wait on another application. Compositors
  lacking data-control may require XWayland. Failure logs to stderr without ending the shell.
  Pasting normalizes CRLF, strips controls except tabs/newlines (including embedded ESC),
  and uses `nc_parser::encode_paste` when the child enables mode 2004. Otherwise newline
  maps to Enter, so plain multiline pastes can execute commands immediately.

## Stream edge cases found during review

An initial implementation collected each read with `Parser::feed`, then applied events.
Resetting the terminal (`ESC c`, RIS) replaced the parser too, losing a following incomplete
sequence at the end of the same read. `feed_each` now dispatches immediately while the
stream parser lives outside the resettable state. This also avoids a whole event vector per
read. A regression stream splits RGB styling immediately after reset. The adversarial corpus
also checks that an oversized OSC is discarded through its terminator and that scrolling
past the history limit evicts the oldest row.

## Build and distribution

- Target Linux first: this is the platform exercised with a real desktop, Unix PTY,
  `stty` and shell. The window, clipboard and PTY dependencies have other backends,
  but they are unverified. Rust 2024 was already in use. The Linux locked dependency
  graph includes `cosmic-text`, `font-types` and `smol_str` requiring Rust 1.89;
  declare that floor and retain `Cargo.lock` for repeatable application builds.
- A prefix-relative tarball contains the native executable, a freedesktop launcher using
  the standard terminal icon, the MIT license, and user and design docs. This works with a
  per-user prefix or distribution staging, needs no privileged installer and avoids
  maintaining distro-specific dependency names. It does not bundle libc, fonts or a shell.
  The launcher resolves via `PATH`. Run packaging on the target architecture; the filename
  uses the host architecture. The script accepts a binary path to support staging
  independently of Cargo build profiles.

## Verification and maintenance

- CI checks formatting, compilation, Clippy with warnings denied, and tests on stable Linux.
  A separate job checks the declared minimum compiler so newer language or dependency
  requirements are visible. The stable job validates the desktop file, builds a release
  archive, extracts it and exercises that binary under Xvfb before publishing the archive
  as a workflow artifact. No tag, release or push is implicit.
- Keep deterministic headless tests as the local default. The optional Python smoke child
  sets a **raw** PTY, sends cursor-position queries across primary/alternate switches, and
  fails on wrong bytes, EOF or timeout. This tests both directions of the actual winit
  event loop; canonical input would wait for a newline and mask the answer. Python is
  test-only. A reply verifies state and transport, not visual fidelity.
- For manual checks, inspect an interactive prompt, Ctrl+C, arrow history, a multi-line paste,
  wide glyph alignment, wheel navigation during output, resize while running `stty size`,
  a full-screen editor and its return to the prompt. Compositor-specific IME, clipboard
  ownership, display scaling and font coverage still require desktop testing.

### Local verification record

On Linux x86-64 with Cargo 1.100.1, formatting, locked `cargo check`, Clippy with `-D warnings`
and all 25 Rust tests passed. `desktop-file-validate` accepted the launcher. The Linux script
was exercised with the debug binary and the archive contains the executable, desktop entry,
license and docs. The packaged executable passed `tests/pty_smoke.py` on the local desktop,
and an isolated Xwayland run verified directional focus, tabs, splits and PTY geometry. The
Rust 1.89 job and optimized Xvfb build are configured for CI; they were not run locally.
