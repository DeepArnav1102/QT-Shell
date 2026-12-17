use nc_parser::Style;
use smol_str::SmolStr;
use std::{collections::VecDeque, ops::Range, rc::Rc};
use unicode_width::UnicodeWidthChar;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_motion_keeps_snapshots_but_edits_detach_only_the_changed_row() {
        let mut screen = Screen::new(4, 2, 2);
        let before = screen.rows.clone();
        screen.move_to(1, 3);
        assert!(Rc::ptr_eq(&before[1], &screen.rows[1]));
        screen.print('a', true, false);
        assert!(Rc::ptr_eq(&before[0], &screen.rows[0]));
        assert!(!Rc::ptr_eq(&before[1], &screen.rows[1]));
        assert_eq!(before[1].text(), "    ");
        assert_eq!(screen.rows[1].text(), "   a");
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub text: SmolStr,
    /// A wide character owns its following zero-width continuation cell.
    pub width: usize,
    pub style: Style,
}

impl Cell {
    fn blank(style: Style) -> Self {
        Self {
            text: SmolStr::new_static(" "),
            width: 1,
            style: Style {
                background: style.background,
                ..Style::default()
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub cells: Vec<Cell>,
    pub wrapped: bool,
}

impl Line {
    fn new(columns: usize, style: Style) -> Rc<Self> {
        Rc::new(Self {
            cells: vec![Cell::blank(style); columns],
            wrapped: false,
        })
    }

    // An edit boundary may bisect a wide character. Blank both halves first.
    fn split_at(&mut self, col: usize, blank: &Cell) {
        if col > 0 && self.cells.get(col).is_some_and(|c| c.width == 0) {
            self.cells[col - 1..=col].fill(blank.clone());
        }
    }

    fn clear(&mut self, range: Range<usize>, blank: &Cell) {
        self.split_at(range.start, blank);
        self.split_at(range.end, blank);
        if range.end == self.cells.len() {
            self.wrapped = false;
        }
        self.cells[range].fill(blank.clone());
    }

    fn resize(&mut self, columns: usize) {
        let blank = Cell::blank(Style::default());
        self.split_at(columns, &blank);
        self.cells.resize(columns, blank);
        self.wrapped = false;
    }

    pub fn text(&self) -> String {
        self.cells.iter().map(|c| c.text.as_str()).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub column: usize,
    pub style: Style,
    wrap_pending: bool,
}

pub(super) struct Screen {
    pub columns: usize,
    pub rows: Vec<Rc<Line>>,
    pub cursor: Cursor,
    pub saved: Cursor,
    pub region: Range<usize>,
    pub history: VecDeque<Rc<Line>>,
    pub offset: usize,
    history_limit: usize,
}

impl Screen {
    pub fn new(columns: usize, height: usize, history_limit: usize) -> Self {
        Self {
            columns,
            rows: vec![Line::new(columns, Style::default()); height],
            cursor: Cursor::default(),
            saved: Cursor::default(),
            region: 0..height,
            history: VecDeque::new(),
            offset: 0,
            history_limit,
        }
    }

    pub fn visible(&self, row: usize) -> Option<&Rc<Line>> {
        if row < self.offset {
            self.history.get(self.history.len() - self.offset + row)
        } else {
            self.rows.get(row - self.offset)
        }
    }

    pub fn resize(&mut self, columns: usize, height: usize) {
        // Preserve the cursor line rather than cutting the prompt off the bottom.
        let shift = (self.cursor.row + 1).saturating_sub(height);
        self.scroll(0..self.rows.len(), shift, true);
        self.rows
            .resize(height, Line::new(columns, Style::default()));
        if columns != self.columns {
            for line in self.rows.iter_mut().chain(&mut self.history) {
                Rc::make_mut(line).resize(columns);
            }
        }
        self.columns = columns;
        self.region = 0..height;
        for cursor in [&mut self.cursor, &mut self.saved] {
            cursor.row = cursor.row.saturating_sub(shift).min(height - 1);
            cursor.column = cursor.column.min(columns - 1);
            cursor.wrap_pending = false;
        }
    }

    pub fn move_to(&mut self, row: usize, col: usize) {
        self.cursor.row = row.min(self.rows.len() - 1);
        self.cursor.column = col.min(self.columns - 1);
        self.cursor.wrap_pending = false;
    }

    pub fn scroll(&mut self, region: Range<usize>, count: usize, up: bool) {
        let n = count.min(region.len());
        if n == 0 {
            return;
        }
        let full = region == (0..self.rows.len());
        let lines = &mut self.rows[region];
        let blank = Line::new(self.columns, self.cursor.style);
        if up {
            if full && self.history_limit != 0 {
                self.history.extend(lines[..n].iter().cloned());
                self.history
                    .drain(..self.history.len().saturating_sub(self.history_limit));
                if self.offset > 0 {
                    self.offset = (self.offset + n).min(self.history.len());
                }
            }
            lines.rotate_left(n);
            let start = lines.len() - n;
            lines[start..].fill(blank);
        } else {
            lines.rotate_right(n);
            lines[..n].fill(blank);
        }
    }

    pub fn index(&mut self, reverse: bool) {
        self.cursor.wrap_pending = false;
        let row = self.cursor.row;
        if (reverse && row == self.region.start) || (!reverse && row + 1 == self.region.end) {
            self.scroll(self.region.clone(), 1, !reverse);
        } else if reverse {
            self.cursor.row = row.saturating_sub(1);
        } else {
            self.cursor.row = (row + 1).min(self.rows.len() - 1);
        }
    }

    pub fn erase(&mut self, rows: Range<usize>, columns: Range<usize>) {
        let blank = Cell::blank(self.cursor.style);
        for row in &mut self.rows[rows] {
            Rc::make_mut(row).clear(columns.clone(), &blank);
        }
        self.cursor.wrap_pending = false;
    }

    pub fn shift(&mut self, count: usize, insert: bool) {
        let col = self.cursor.column;
        let n = count.min(self.columns - col);
        let blank = Cell::blank(self.cursor.style);
        let line = Rc::make_mut(&mut self.rows[self.cursor.row]);
        line.split_at(col, &blank);
        if insert {
            line.split_at(self.columns - n, &blank);
            line.cells[col..].rotate_right(n);
            line.cells[col..col + n].fill(blank);
        } else {
            line.split_at(col + n, &blank);
            line.cells[col..].rotate_left(n);
            line.cells[self.columns - n..].fill(blank);
        }
        self.cursor.wrap_pending = false;
    }

    pub fn print(&mut self, ch: char, wrap: bool, insert: bool) {
        let Some(width) = ch.width() else { return };
        if width == 0 {
            let Some(mut col) =
                (self.cursor.column + usize::from(self.cursor.wrap_pending)).checked_sub(1)
            else {
                return;
            };
            let cells = &mut Rc::make_mut(&mut self.rows[self.cursor.row]).cells;
            if cells[col].width == 0 {
                col = col.saturating_sub(1);
            }
            if cells[col].text.len() < 64 {
                cells[col].text = format!("{}{ch}", cells[col].text).into();
            }
            return;
        }
        let (ch, width) = if width > self.columns {
            ('�', 1)
        } else {
            (ch, width)
        };
        if self.cursor.wrap_pending || self.cursor.column + width > self.columns {
            if wrap {
                Rc::make_mut(&mut self.rows[self.cursor.row]).wrapped = true;
                self.index(false);
                self.cursor.column = 0;
            } else if self.cursor.column + width > self.columns {
                return;
            }
        }
        if insert {
            self.shift(width, true);
        }
        let Cursor {
            row, column, style, ..
        } = self.cursor;
        let line = Rc::make_mut(&mut self.rows[row]);
        let end = column + width;
        line.clear(column..end, &Cell::blank(style));
        line.cells[column] = Cell {
            text: SmolStr::new(ch.encode_utf8(&mut [0; 4])),
            width,
            style,
        };
        if width == 2 {
            line.cells[column + 1] = Cell {
                text: SmolStr::default(),
                width: 0,
                style,
            };
        }
        self.cursor.wrap_pending = end == self.columns && wrap;
        self.cursor.column = end.min(self.columns - 1);
    }
}
