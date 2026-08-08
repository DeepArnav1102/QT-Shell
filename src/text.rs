use cosmic_text::{Attrs, Buffer, FontSystem, Metrics, Shaping, SwashCache};

pub struct TextRenderer {
    font_system: FontSystem,
    swash_cache: SwashCache,
    buffer: Buffer,
}

impl TextRenderer {
    pub fn new() -> Self {
        let mut font_system = FontSystem::new();
        let metrics = Metrics::new(20.0, 28.0);
        let buffer = Buffer::new(&mut font_system, metrics);

        Self {
            font_system,
            swash_cache: SwashCache::new(),
            buffer,
        }
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        let mut buffer = self.buffer.borrow_with(&mut self.font_system);

        buffer.set_size(Some(width), Some(height));
    }

    pub fn set_text(&mut self, text: &str) {
        let mut buffer = self.buffer.borrow_with(&mut self.font_system);

        buffer.set_text(text, &Attrs::new(), Shaping::Advanced, None);
    }

    pub fn draw(&mut self, framebuffer: &mut [u32], width: u32, height: u32) {
        let mut buffer = self.buffer.borrow_with(&mut self.font_system);

        buffer.draw(
            &mut self.swash_cache,
            cosmic_text::Color::rgb(255, 255, 255),
            |x, y, w, h, color| {
                let r = color.r() as u32;
                let g = color.g() as u32;
                let b = color.b() as u32;
                let a = color.a() as u32;

                for dy in 0..h {
                    for dx in 0..w {
                        let px = x + dx as i32;
                        let py = y + dy as i32;

                        if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                            continue;
                        }

                        let index = py as usize * width as usize + px as usize;

                        let bg = framebuffer[index];

                        let bg_r = (bg >> 16) & 0xFF;
                        let bg_g = (bg >> 8) & 0xFF;
                        let bg_b = bg & 0xFF;

                        let alpha = a;

                        let out_r = (r * alpha + bg_r * (255 - alpha)) / 255;

                        let out_g = (g * alpha + bg_g * (255 - alpha)) / 255;

                        let out_b = (b * alpha + bg_b * (255 - alpha)) / 255;

                        framebuffer[index] = (out_r << 16) | (out_g << 8) | out_b;
                    }
                }
            },
        );
    }
}
