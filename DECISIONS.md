# Rust Terminal — implementation record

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
  live dimensions by subtracting both padding edges, then dividing by the cell pitch.
  Use physical pixels throughout. Round down to whole cells and clamp at one and the PTY
  `u16` ceiling. Skip zero-sized resize and presentation while minimized. A failed frame
  logs the error and retries on a later redraw; window/surface creation errors reach `main`.
- `Theme` centralizes the original 15 px, 9×22 default, padding, default colors and palette.
  Environment overrides avoid a config parser or a new file format. Font size is bounded
  to 8–48 px and padding to 0–64. Choose the system monospace face with fallback. Fixed
  3:5 width and 3:2 height relative to font size keep geometry deterministic; they can clip
  unusually large bearings. No automatic DPI scaling or live reload. The first 16 colors
  are tuned for dark backgrounds; the rest follow the xterm cube and grey ramp.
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
