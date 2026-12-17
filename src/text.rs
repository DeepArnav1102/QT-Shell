use crate::theme::Theme;
use cosmic_text::{
    Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight, Wrap,
};
use rust_terminal::terminal::Cell;
use smol_str::SmolStr;
use std::collections::HashMap;

type MaskPixel = (usize, usize, u8);
type GlyphKey = (SmolStr, bool, bool);

pub struct TextRenderer {
    fonts: FontSystem,
    swash: SwashCache,
    buffer: Buffer,
    masks: HashMap<GlyphKey, Vec<MaskPixel>>,
    ui: Buffer,
    labels: HashMap<SmolStr, Vec<MaskPixel>>,
}

impl TextRenderer {
    pub fn new(theme: Theme) -> Self {
        let mut fonts = FontSystem::new();
        let mut buffer = Buffer::new(
            &mut fonts,
            Metrics::new(theme.font as f32, theme.height as f32),
        );
        buffer.set_wrap(Wrap::None);
        buffer.set_monospace_width(Some(theme.width as f32));
        let mut ui = Buffer::new(&mut fonts, Metrics::new(13.0, 20.0));
        ui.set_wrap(Wrap::None);
        Self {
            fonts,
            swash: SwashCache::new(),
            buffer,
            masks: HashMap::new(),
            ui,
            labels: HashMap::new(),
        }
    }

    // Only the menu's fixed labels and bounded font sizes use this cache.
    pub fn label(&mut self, text: &str) -> &[MaskPixel] {
        self.labels.entry(text.into()).or_insert_with(|| {
            rasterize(
                &mut self.ui,
                &mut self.fonts,
                &mut self.swash,
                text,
                &Attrs::new()
                    .family(Family::SansSerif)
                    .weight(Weight::MEDIUM),
            )
        })
    }

    pub fn set_font(&mut self, theme: Theme) {
        self.buffer
            .set_metrics(Metrics::new(theme.font as f32, theme.height as f32));
        self.buffer.set_monospace_width(Some(theme.width as f32));
        self.masks.clear();
        self.swash = SwashCache::new();
    }

    pub fn mask(&mut self, cell: &Cell) -> &[MaskPixel] {
        if self.masks.len() >= 1024 {
            self.masks.clear();
            self.swash = SwashCache::new();
        }
        let key = (cell.text.clone(), cell.style.bold, cell.style.italic);
        self.masks
            .entry(key)
            .or_insert_with_key(|(text, bold, italic)| {
                let attrs = Attrs::new()
                    .family(Family::Monospace)
                    .weight(if *bold { Weight::BOLD } else { Weight::NORMAL })
                    .style(if *italic {
                        Style::Italic
                    } else {
                        Style::Normal
                    });
                rasterize(
                    &mut self.buffer,
                    &mut self.fonts,
                    &mut self.swash,
                    text,
                    &attrs,
                )
            })
    }
}

fn rasterize(
    buffer: &mut Buffer,
    fonts: &mut FontSystem,
    swash: &mut SwashCache,
    text: &str,
    attrs: &Attrs<'_>,
) -> Vec<MaskPixel> {
    let mut buffer = buffer.borrow_with(fonts);
    buffer.set_text(text, attrs, Shaping::Advanced, None);
    let mut mask = Vec::new();
    buffer.draw(swash, Color::rgb(255, 255, 255), |x, y, w, h, c| {
        for py in y..y + h as i32 {
            for px in x..x + w as i32 {
                if px >= 0 && py >= 0 {
                    mask.push((px as usize, py as usize, c.a()));
                }
            }
        }
    });
    mask
}
