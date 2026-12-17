use super::Cell;

pub struct Screen {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
    dirty: bool,
}

impl Screen {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cells: vec![Cell::default(); width * height],
            dirty: true,
        }
    }

    pub fn get_mut(&mut self, row: usize, column: usize) -> Option<&mut Cell> {
        if row >= self.height || column >= self.width {
            return None;
        }

        let index = row * self.width + column;

        Some(&mut self.cells[index])
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn set(&mut self, row: usize, column: usize, character: char) {
        let changed = if let Some(cell) = self.get_mut(row, column) {
            if cell.character == character {
                false
            } else {
                cell.character = character;
                true
            }
        } else {
            false
        };

        if changed {
            self.dirty = true;
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    pub fn row_as_string(&self, row: usize) -> String {
        if row >= self.height {
            return String::new();
        }

        let start = row * self.width;
        let end = start + self.width;

        self.cells[start..end]
            .iter()
            .map(|cell| cell.character)
            .collect()
    }

    pub fn as_text(&self) -> String {
        let mut text = String::with_capacity(self.height * (self.width + 1));

        for row in 0..self.height {
            if row > 0 {
                text.push('\n');
            }
            text.push_str(&self.row_as_string(row));
        }

        text
    }
}
