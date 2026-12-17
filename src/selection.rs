use crate::theme::{BAR_HEIGHT, Theme};
use rust_terminal::terminal::Terminal;
use std::ops::Range;
use winit::dpi::PhysicalPosition;

type Point = (usize, usize); // row, column; tuple ordering is reading order

#[derive(Default)]
pub struct Selection {
    anchor: Option<Point>,
    pointer: Point,
    end: Point,
    pub dragging: bool,
}

impl Selection {
    pub fn clear(&mut self) {
        self.anchor = None;
        self.dragging = false;
    }

    pub fn mouse(&mut self, pressed: bool) {
        if pressed {
            self.anchor = Some(self.pointer);
            self.end = self.pointer;
        }
        self.dragging = pressed;
    }

    pub fn motion(&mut self, pos: PhysicalPosition<f64>, theme: Theme, terminal: &Terminal) {
        let (columns, rows) = terminal.size();
        let row = (pos.y as usize).saturating_sub(BAR_HEIGHT + theme.padding) / theme.height;
        let col = (pos.x as usize).saturating_sub(theme.padding) / theme.width;
        let point = (row.min(rows - 1), col.min(columns - 1));
        self.pointer = point;
        if self.dragging {
            self.end = point;
        }
    }

    pub fn ranges(&self, terminal: &Terminal) -> impl Iterator<Item = (usize, Range<usize>)> {
        self.anchor.into_iter().flat_map(move |anchor| {
            let (first, last) = (anchor.min(self.end), anchor.max(self.end));
            (first.0..=last.0).filter_map(move |row| {
                let cells = &terminal.line(row)?.cells;
                let mut start = if row == first.0 { first.1 } else { 0 };
                let mut end = if row == last.0 {
                    last.1 + 1
                } else {
                    cells.len()
                };
                if cells.get(start)?.width == 0 {
                    start = start.saturating_sub(1);
                }
                if cells.get(end - 1)?.width == 2 {
                    end += 1;
                }
                Some((row, start..end))
            })
        })
    }

    pub fn text(&self, terminal: &Terminal) -> String {
        let mut result = String::new();
        let mut newline = false;
        for (row, range) in self.ranges(terminal) {
            let Some(line) = terminal.line(row) else {
                continue;
            };
            if newline {
                result.push('\n');
            }
            let text: String = line.cells[range].iter().map(|c| c.text.as_str()).collect();
            newline = !line.wrapped;
            result.push_str(if newline {
                text.trim_end_matches(' ')
            } else {
                &text
            });
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_pointer_below_menu_to_the_correct_terminal_row() {
        let mut terminal = Terminal::new(4, 3);
        terminal.write_output(b"ab\r\ncd\r\nef");
        let theme = Theme::new(15);
        let mut selection = Selection::default();
        let y = BAR_HEIGHT + theme.padding + theme.height;
        selection.motion(PhysicalPosition::new(6.0, y as f64), theme, &terminal);
        selection.mouse(true);
        assert_eq!(selection.text(&terminal), "c");
    }

    #[test]
    fn reverse_drag_includes_wide_glyph_and_only_hard_breaks() {
        let mut terminal = Terminal::new(4, 3);
        terminal.write_output("界abcd\r\nx".as_bytes());
        let selection = Selection {
            anchor: Some((2, 2)),
            end: (0, 1),
            ..Selection::default()
        };
        assert_eq!(selection.text(&terminal), "界abcd\nx");
    }
}
