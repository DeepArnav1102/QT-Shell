pub mod menu;

use crate::{
    text::TextRenderer,
    theme::Theme,
    workspace::{Rect, Workspace},
};
use nc_parser::{CursorStyle, UnderlineStyle};
use rust_terminal::terminal::{Line, Terminal};
use softbuffer::{Context, SoftBufferError, Surface};
use std::{num::NonZeroU32, rc::Rc, sync::Arc};
use winit::{dpi::PhysicalSize, window::Window};

pub struct Renderer {
    surface: Surface<Arc<Window>, Arc<Window>>,
    text: TextRenderer,
    theme: Theme,
    image: Vec<u32>,
    last: Vec<Rc<Line>>,
    size: PhysicalSize<u32>,
}

impl Renderer {
    pub fn new(window: Arc<Window>, theme: Theme) -> Result<Self, SoftBufferError> {
        let context = Context::new(window.clone())?;
        Ok(Self {
            surface: Surface::new(&context, window)?,
            text: TextRenderer::new(theme),
            theme,
            image: Vec::new(),
            last: Vec::new(),
            size: PhysicalSize::new(0, 0),
        })
    }

    pub fn set_theme(&mut self, theme: Theme) {
        if theme.font != self.theme.font {
            self.text.set_font(theme);
        }
        self.theme = theme;
        self.invalidate();
    }

    pub fn invalidate(&mut self) {
        self.last.clear();
    }

    pub fn render(
        &mut self,
        workspace: &Workspace,
        size: PhysicalSize<u32>,
        blink: bool,
        menu: &menu::MenuBar,
    ) -> Result<(), SoftBufferError> {
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return Ok(());
        };
        let (width, height) = (size.width as usize, size.height as usize);
        if self.size != size {
            self.surface.resize(w, h)?;
            self.size = size;
            self.image.resize(width * height, 0);
            self.last.clear();
        }
        let t = self.theme;
        let full = self.last.is_empty();
        if full {
            self.image.fill(blend(t.fg, t.bg, 65));
        }
        let mut index = 0;
        for id in &workspace.visible {
            let pane = &workspace.panes[id];
            let mut canvas = Canvas::pane(&mut self.image, width, pane.rect);
            if full {
                canvas.rect(0, 0, pane.rect.w, pane.rect.h, t.bg);
            }
            for row in 0..pane.terminal.size().1 {
                let line = pane.terminal.line(row).unwrap();
                if full {
                    canvas.line(&mut self.text, t, row, line);
                    self.last.push(line.clone());
                } else if pane.sync_deadline.is_none() && !Rc::ptr_eq(&self.last[index], line) {
                    canvas.line(&mut self.text, t, row, line);
                    self.last[index] = line.clone();
                }
                index += 1;
            }
        }
        let mut frame = self.surface.buffer_mut()?;
        frame.copy_from_slice(&self.image);
        for id in &workspace.visible {
            let pane = &workspace.panes[id];
            let mut canvas = Canvas::pane(&mut frame, width, pane.rect);
            for (row, range) in pane.selection.ranges(&pane.terminal) {
                canvas.invert(
                    t.padding + range.start * t.width,
                    t.padding + row * t.height,
                    range.len() * t.width,
                    t.height,
                );
            }
            if *id == workspace.focus() {
                if pane.sync_deadline.is_none() {
                    canvas.cursor(t, &pane.terminal, blink);
                }
                if workspace.visible.len() > 1 {
                    canvas.rect(0, 0, pane.rect.w, 2, t.palette().colors[4]);
                }
            }
        }
        let mut window = Canvas {
            pixels: &mut frame,
            width,
            height,
            stride: width,
        };
        menu.draw(&mut window, &mut self.text, t, workspace.tabs());
        frame.present()
    }
}

struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> Canvas<'a> {
    fn pane(pixels: &'a mut [u32], stride: usize, rect: Rect) -> Self {
        let start = (rect.y * stride + rect.x).min(pixels.len());
        Self {
            pixels: &mut pixels[start..],
            width: rect.w,
            height: rect.h,
            stride,
        }
    }

    fn invert(&mut self, x: usize, y: usize, w: usize, h: usize) {
        for row in y..(y + h).min(self.height) {
            for col in x..(x + w).min(self.width) {
                self.pixels[row * self.stride + col] ^= 0xffffff;
            }
        }
    }

    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u32) {
        if x >= self.width {
            return;
        }
        for row in y..(y + h).min(self.height) {
            let start = row * self.stride + x;
            self.pixels[start..start + w.min(self.width - x)].fill(color);
        }
    }

    fn line(&mut self, text: &mut TextRenderer, t: Theme, row: usize, line: &Line) {
        let y = t.padding + row * t.height;
        let scheme = t.palette();
        for (col, cell) in line.cells.iter().enumerate() {
            if cell.width == 0 {
                continue;
            }
            let x = t.padding + col * t.width;
            let w = t.width * cell.width;
            let style = cell.style;
            let mut fg = scheme.resolve(style.foreground, t.fg);
            let mut bg = scheme.resolve(style.background, t.bg);
            if style.inverse {
                std::mem::swap(&mut fg, &mut bg);
            }
            if style.dim {
                fg = blend(fg, bg, 150);
            }
            self.rect(x, y, w, t.height, bg);
            if style.hidden {
                continue;
            }
            if cell.text != " " && !self.cell_graphic(&cell.text, x, y, w, t.height, fg) {
                for &(dx, dy, alpha) in text.mask(cell) {
                    if dx < w && dy < t.height && x + dx < self.width && y + dy < self.height {
                        let p = &mut self.pixels[(y + dy) * self.stride + x + dx];
                        *p = blend(fg, *p, alpha);
                    }
                }
            }
            if style.underline_style != UnderlineStyle::None {
                let color = scheme.resolve(style.underline_color, fg);
                self.rect(x, y + t.height - 3, w, 1, color);
                if style.double_underline {
                    self.rect(x, y + t.height - 1, w, 1, color);
                }
            }
            if style.strikethrough {
                self.rect(x, y + t.height / 2, w, 1, fg);
            }
            if style.overline {
                self.rect(x, y, w, 1, fg);
            }
        }
    }

    // Fonts often leave side bearings or line spacing around these glyphs.
    // Draw to the actual cell edges so adjacent rows join even at odd sizes.
    fn cell_graphic(
        &mut self,
        text: &str,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        fg: u32,
    ) -> bool {
        let mut chars = text.chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            return false;
        };
        match ch {
            '▀' => self.rect(x, y, w, h / 2, fg),
            '▁'..='█' => {
                let eighths = ch as usize - '▁' as usize + 1;
                let top = h * (8 - eighths) / 8;
                self.rect(x, y + top, w, h - top, fg);
            }
            '▉'..='▏' => {
                let eighths = '▏' as usize - ch as usize + 1;
                self.rect(x, y, (w * eighths / 8).max(1), h, fg);
            }
            '▐' => self.rect(x + w / 2, y, w - w / 2, h, fg),
            '─' | '━' | '│' | '┃' | '╵' | '╷' | '╹' | '╻' => {
                let heavy = matches!(ch, '━' | '┃' | '╹' | '╻');
                let stroke = if heavy {
                    (w / 3).max(2)
                } else {
                    (w / 8).max(1)
                };
                if matches!(ch, '─' | '━') {
                    self.rect(x, y + (h - stroke) / 2, w, stroke, fg);
                } else {
                    let start = if matches!(ch, '╷' | '╻') {
                        h / 2
                    } else {
                        0
                    };
                    let end = if matches!(ch, '╵' | '╹') {
                        h / 2
                    } else {
                        h
                    };
                    self.rect(x + (w - stroke) / 2, y + start, stroke, end - start, fg);
                }
            }
            _ => return false,
        }
        true
    }

    fn cursor(&mut self, t: Theme, terminal: &Terminal, blink: bool) {
        use CursorStyle::*;
        let Some(cursor) = terminal.cursor() else {
            return;
        };
        let style = terminal.cursor_style();
        if !blink && !matches!(style, SteadyBar | SteadyBlock | SteadyUnderline) {
            return;
        }
        let x = t.padding + cursor.column * t.width;
        let y = t.padding + cursor.row * t.height;
        match style {
            SteadyBar | BlinkingBar => self.rect(x, y, 2, t.height, t.fg),
            SteadyBlock | BlinkingBlock => self.invert(x, y, t.width, t.height),
            _ => self.rect(x, y + t.height - 2, t.width, 2, t.fg),
        }
    }
}

fn blend(fg: u32, bg: u32, alpha: u8) -> u32 {
    let a = u32::from(alpha);
    let channel = |shift: u32| {
        let f = (fg >> shift) & 255;
        let b = (bg >> shift) & 255;
        ((f * a + b * (255 - a)) / 255) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_and_border_cells_join_across_odd_height_rows() {
        let mut pixels = [0; 9 * 42];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 9,
            height: 42,
            stride: 9,
        };
        canvas.cell_graphic("▀", 0, 0, 9, 21, 1);
        canvas.cell_graphic("▄", 0, 0, 9, 21, 2);
        canvas.cell_graphic("█", 0, 21, 9, 21, 3);
        assert_eq!(&canvas.pixels[..90], &[1; 90]);
        assert_eq!(&canvas.pixels[90..189], &[2; 99]);
        assert_eq!(&canvas.pixels[189..], &[3; 189]);
        canvas.cell_graphic("┃", 0, 0, 9, 21, 4);
        canvas.cell_graphic("╹", 0, 21, 9, 21, 4);
        assert!((0..31).all(|row| canvas.pixels[row * 9 + 4] == 4));
        assert_eq!(canvas.pixels[31 * 9 + 4], 3);
    }

    #[test]
    fn paints_styles_and_glyphs_without_a_window() {
        let theme = Theme::new(15);
        let mut terminal = Terminal::new(3, 1);
        terminal.write_output(b"\x1b[48;2;1;2;3m A\x1b[7m ");
        let mut pixels = vec![0; 40 * 32];
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width: 40,
            height: 32,
            stride: 40,
        };
        canvas.line(
            &mut TextRenderer::new(theme),
            theme,
            0,
            terminal.line(0).unwrap(),
        );
        assert_eq!(pixels[6 * 40 + 6], 0x010203);
        assert_eq!(pixels[6 * 40 + 24], theme.fg);
        assert!((6..28).any(|y| {
            pixels[y * 40 + 15..y * 40 + 24]
                .iter()
                .any(|&p| p != 0x010203)
        }));
    }
}
