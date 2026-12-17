use softbuffer::{Context, Surface};
use std::{num::NonZeroU32, sync::Arc};
use winit::window::Window;

use crate::text::{CELL_HEIGHT, CELL_WIDTH, TextRenderer};
use rust_terminal::terminal::{Cursor, Terminal};

pub struct Renderer {
    surface: Surface<Arc<Window>, Arc<Window>>,
    pub text: TextRenderer,
    width: u32,
    height: u32,
}

impl Renderer {
    pub fn new(window: Arc<Window>) -> Self {
        let context = Context::new(window.clone()).unwrap();
        let surface = Surface::new(&context, window).unwrap();

        Self {
            surface,
            width: 0,
            height: 0,
            text: TextRenderer::new(),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        self.width = width;
        self.height = height;

        self.surface
            .resize(
                NonZeroU32::new(width).unwrap(),
                NonZeroU32::new(height).unwrap(),
            )
            .unwrap();

        self.text.resize(width as f32, height as f32);
    }

    pub fn render(&mut self, terminal: &Terminal, dirty: bool, blink: bool) {
        if dirty {
            let rows: Vec<_> = (0..terminal.size().1)
                .filter_map(|r| terminal.line(r).map(|l| l.text()))
                .collect();
            self.text.set_text(&rows.join("\n"));
        }

        let mut frame = self.surface.buffer_mut().unwrap();

        frame.fill(0x000000);

        self.text.draw(&mut frame, self.width, self.height);
        if blink && let Some(cursor) = terminal.cursor() {
            Self::draw_cursor_underline(&mut frame, &cursor, self.width, self.height);
        }

        frame.present().unwrap();
    }

    fn draw_cursor_underline(frame: &mut [u32], cursor: &Cursor, width: u32, height: u32) {
        const UNDERLINE_HEIGHT: usize = 2;

        let start_x = cursor.column.saturating_mul(CELL_WIDTH);
        let start_y = cursor
            .row
            .saturating_mul(CELL_HEIGHT)
            .saturating_add(CELL_HEIGHT - UNDERLINE_HEIGHT);
        let frame_width = width as usize;
        let frame_height = height as usize;

        for y in start_y..start_y.saturating_add(UNDERLINE_HEIGHT).min(frame_height) {
            for x in start_x..start_x.saturating_add(CELL_WIDTH).min(frame_width) {
                frame[y * frame_width + x] = 0xFFFFFF;
            }
        }
    }
}
