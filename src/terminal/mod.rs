mod screen;

use nc_parser::{
    CsiAction as Csi, CursorStyle, EraseDisplayMode as Display, EraseLineMode as Erase, Event,
    Parser,
};
use screen::Screen;
pub use screen::{Cell, Cursor, Line};
use std::rc::Rc;

const HISTORY: usize = 2_000;

pub struct Terminal {
    parser: Parser,
    partial: Vec<u8>,
    ignoring_string: bool,
    screen: Screen,
    primary: Option<Screen>,
    wrap: bool,
    insert: bool,
    origin: bool,
    visible: bool,
    application_cursor: bool,
    bracketed_paste: bool,
    synchronized: bool,
    cursor_style: CursorStyle,
    last: Option<char>,
}

impl Terminal {
    pub fn new(columns: usize, rows: usize) -> Self {
        Self {
            parser: Parser::new(),
            partial: Vec::new(),
            ignoring_string: false,
            screen: Screen::new(columns.max(1), rows.max(1), HISTORY),
            primary: None,
            wrap: true,
            insert: false,
            origin: false,
            visible: true,
            application_cursor: false,
            bracketed_paste: false,
            synchronized: false,
            cursor_style: CursorStyle::default(),
            last: None,
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.screen.columns, self.screen.rows.len())
    }

    pub fn resize(&mut self, columns: usize, rows: usize) {
        let (columns, rows) = (columns.max(1), rows.max(1));
        if self.size() != (columns, rows) {
            self.screen.resize(columns, rows);
            if let Some(primary) = &mut self.primary {
                primary.resize(columns, rows);
            }
        }
    }

    pub fn line(&self, row: usize) -> Option<&Rc<Line>> {
        if row >= self.screen.rows.len() {
            return None;
        }
        self.screen.visible(row)
    }

    pub fn cursor(&self) -> Option<Cursor> {
        (self.visible && self.screen.offset == 0).then_some(self.screen.cursor)
    }

    pub fn cursor_style(&self) -> CursorStyle {
        self.cursor_style
    }
    pub fn application_cursor(&self) -> bool {
        self.application_cursor
    }
    pub fn bracketed_paste(&self) -> bool {
        self.bracketed_paste
    }
    pub fn synchronized(&self) -> bool {
        self.synchronized
    }
    pub fn alternate(&self) -> bool {
        self.primary.is_some()
    }

    /// Positive distances move toward older output.
    pub fn scroll_view(&mut self, distance: isize) {
        let s = &mut self.screen;
        s.offset = s
            .offset
            .saturating_add_signed(distance)
            .min(s.history.len());
    }

    /// Apply a PTY read, returning any protocol replies to send back to the PTY.
    pub fn write_output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut replies = Vec::new();
        // Keep the stream parser alive even when RIS resets the screen in this read.
        let mut parser = std::mem::take(&mut self.parser);
        parser.feed_each(bytes, |event| {
            // nc-parser reports seven-bit APC/PM/SOS as bare escapes. Discard
            // their contents (e.g. a graphics probe) through ST, CAN or SUB.
            if self.ignoring_string {
                match event {
                    Event::Escape(seq) if seq.final_byte == b'\\' => self.ignoring_string = false,
                    Event::Control(0x18 | 0x1a) => self.ignoring_string = false,
                    _ => {}
                }
                return;
            }
            if let Event::Print(text) = event {
                self.print_bytes(text);
                return;
            }
            if !self.partial.is_empty() {
                self.partial.clear();
                self.print('�');
            }
            match event {
                Event::Control(byte) => self.control(byte),
                Event::Escape(seq) if seq.intermediates.is_empty() => self.escape(seq.final_byte),
                Event::Csi(seq) => {
                    // The parser otherwise decodes e.g. modifyOtherKeys (>4;1m)
                    // as SGR underline + bold, and keyboard flags (>u) as restore.
                    match seq.parameter_bytes.first() {
                        Some(b'>') if seq.final_byte == b'c' => {
                            self.csi(seq.action(), &mut replies)
                        }
                        Some(b'<'..=b'>') => {}
                        _ => self.csi(seq.action(), &mut replies),
                    }
                }
                _ => {}
            }
        });
        self.parser = parser;
        replies
    }

    fn print_bytes(&mut self, mut bytes: Vec<u8>) {
        if !self.partial.is_empty() {
            self.partial.append(&mut bytes);
            bytes = std::mem::take(&mut self.partial);
        }
        let mut rest = bytes.as_slice();
        loop {
            match std::str::from_utf8(rest) {
                Ok(text) => {
                    for ch in text.chars() {
                        self.print(ch);
                    }
                    return;
                }
                Err(err) => {
                    let (valid, tail) = rest.split_at(err.valid_up_to());
                    for ch in String::from_utf8_lossy(valid).chars() {
                        self.print(ch);
                    }
                    let Some(n) = err.error_len() else {
                        self.partial.extend_from_slice(tail);
                        return;
                    };
                    self.print('�');
                    rest = &tail[n..];
                }
            }
        }
    }

    fn print(&mut self, ch: char) {
        self.last = Some(ch);
        self.screen.print(ch, self.wrap, self.insert);
    }

    fn control(&mut self, byte: u8) {
        let s = &mut self.screen;
        let Cursor { row, column, .. } = s.cursor;
        match byte {
            b'\r' => s.move_to(row, 0),
            b'\n'..=0x0c => s.index(false),
            8 => s.move_to(row, column.saturating_sub(1)),
            b'\t' => s.move_to(row, (column / 8 + 1) * 8),
            _ => {}
        }
    }

    fn escape(&mut self, byte: u8) {
        let s = &mut self.screen;
        match byte {
            b'7' => s.saved = s.cursor,
            b'8' => s.cursor = s.saved,
            b'D' => s.index(false),
            b'E' => {
                s.index(false);
                s.cursor.column = 0;
            }
            b'M' => s.index(true),
            b'_' | b'^' | b'X' => self.ignoring_string = true,
            b'c' => *self = Self::new(s.columns, s.rows.len()),
            _ => {}
        }
    }

    fn mode(&mut self, mode: u16, enabled: bool) {
        let s = &mut self.screen;
        match mode {
            1 => self.application_cursor = enabled,
            6 => {
                self.origin = enabled;
                s.move_to(if enabled { s.region.start } else { 0 }, 0);
            }
            7 => self.wrap = enabled,
            25 => self.visible = enabled,
            47 | 1047 | 1049 => {
                if enabled && self.primary.is_none() {
                    let alt = Screen::new(s.columns, s.rows.len(), 0);
                    self.primary = Some(std::mem::replace(s, alt));
                } else if !enabled && let Some(primary) = self.primary.take() {
                    *s = primary;
                }
            }
            1048 if enabled => s.saved = s.cursor,
            1048 => s.cursor = s.saved,
            2004 => self.bracketed_paste = enabled,
            2026 => self.synchronized = enabled,
            _ => {}
        }
    }

    fn csi(&mut self, action: Csi, replies: &mut Vec<u8>) {
        let (cols, rows) = self.size();
        let s = &mut self.screen;
        let Cursor {
            row, column: col, ..
        } = s.cursor;
        let n = |v: u16| usize::from(v.max(1));
        let (top, bottom) = if self.origin {
            (s.region.start, s.region.end)
        } else {
            (0, rows)
        };
        match action {
            Csi::Sgr(actions) => s.cursor.style.apply_sgr_slice(&actions),
            Csi::CursorUp(v) => s.move_to(row.saturating_sub(n(v)).max(top), col),
            Csi::CursorDown(v) => s.move_to((row + n(v)).min(bottom - 1), col),
            Csi::CursorBack(v) => s.move_to(row, col.saturating_sub(n(v))),
            Csi::CursorForward(v) => s.move_to(row, col + n(v)),
            Csi::CursorNextLine(v) => s.move_to((row + n(v)).min(bottom - 1), 0),
            Csi::CursorPreviousLine(v) => s.move_to(row.saturating_sub(n(v)).max(top), 0),
            Csi::CursorHorizontalAbsolute(v) => s.move_to(row, n(v) - 1),
            Csi::CursorPosition { row, col } => {
                s.move_to((top + n(row) - 1).min(bottom - 1), n(col) - 1)
            }
            Csi::Unknown {
                final_byte: b'p',
                is_private: true,
                params,
                intermediates,
            } if intermediates == b"$" && params.len() == 1 => {
                let mode = params[0];
                let enabled = match mode {
                    2004 => self.bracketed_paste,
                    2026 => self.synchronized,
                    _ => return,
                };
                let status = if enabled { 1 } else { 2 };
                replies.extend(format!("\x1b[?{mode};{status}$y").bytes());
            }
            Csi::Unknown {
                final_byte: b'd',
                is_private: false,
                params,
                ..
            } => {
                let target = n(params.first().copied().unwrap_or(1)) - 1;
                s.move_to((top + target).min(bottom - 1), col);
            }
            Csi::SaveCursorPosition => s.saved = s.cursor,
            Csi::RestoreCursorPosition => s.cursor = s.saved,
            Csi::CursorStyle(style) => self.cursor_style = style,
            Csi::EraseInLine(mode) => {
                let range = match mode {
                    Erase::ToStart => 0..col + 1,
                    Erase::ToEnd => col..cols,
                    Erase::All => 0..cols,
                };
                s.erase(row..row + 1, range);
            }
            Csi::EraseInDisplay(mode) => match mode {
                Display::ToStart => {
                    s.erase(0..row, 0..cols);
                    s.erase(row..row + 1, 0..col + 1);
                }
                Display::ToEnd => {
                    s.erase(row..row + 1, col..cols);
                    s.erase(row + 1..rows, 0..cols);
                }
                Display::All => s.erase(0..rows, 0..cols),
                Display::Scrollback => {
                    s.history.clear();
                    s.offset = 0;
                }
            },
            Csi::EraseChars(v) => s.erase(row..row + 1, col..(col + n(v)).min(cols)),
            Csi::InsertChars(v) => s.shift(n(v), true),
            Csi::DeleteChars(v) => s.shift(n(v), false),
            Csi::InsertLines(v) | Csi::DeleteLines(v) if s.region.contains(&row) => {
                s.scroll(
                    row..s.region.end,
                    n(v),
                    matches!(action, Csi::DeleteLines(_)),
                );
                s.move_to(row, 0);
            }
            Csi::ScrollUp(v) => s.scroll(s.region.clone(), n(v), true),
            Csi::ScrollDown(v) => s.scroll(s.region.clone(), n(v), false),
            Csi::SetScrollingRegion { top, bottom } => {
                let start = n(top) - 1;
                let end = if bottom == 0 {
                    rows
                } else {
                    n(bottom).min(rows)
                };
                if start + 1 < end {
                    s.region = start..end;
                    s.move_to(if self.origin { start } else { 0 }, 0);
                }
            }
            Csi::RepeatPrecedingCharacter(v) => {
                if let Some(ch) = self.last {
                    for _ in 0..n(v).min(cols * rows) {
                        self.print(ch);
                    }
                }
            }
            Csi::SetMode(4) => self.insert = true,
            Csi::ResetMode(4) => self.insert = false,
            Csi::SetDecPrivateMode(m) => self.mode(m, true),
            Csi::ResetDecPrivateMode(m) => self.mode(m, false),
            Csi::SetDecPrivateModes(modes) => {
                for m in modes {
                    self.mode(m, true);
                }
            }
            Csi::ResetDecPrivateModes(modes) => {
                for m in modes {
                    self.mode(m, false);
                }
            }
            Csi::DeviceStatusReport(5) => replies.extend(b"\x1b[0n"),
            Csi::DeviceStatusReport(6) => {
                replies.extend(format!("\x1b[{};{}R", row.saturating_sub(top) + 1, col + 1).bytes())
            }
            Csi::DeviceAttributes { secondary: false } => replies.extend(b"\x1b[?1;2c"),
            Csi::DeviceAttributes { secondary: true } => replies.extend(b"\x1b[>0;1;0c"),
            Csi::WindowManipulation { code: 18, .. } => {
                replies.extend(format!("\x1b[8;{rows};{cols}t").bytes())
            }
            _ => {}
        }
    }
}
