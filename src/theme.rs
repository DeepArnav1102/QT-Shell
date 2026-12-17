use nc_parser::Color;
use std::env;
use winit::dpi::PhysicalSize;

pub const BAR_HEIGHT: usize = 36;

pub struct Scheme {
    pub name: &'static str,
    pub colors: [u32; 16],
}

pub static SCHEMES: [Scheme; 4] = [
    Scheme {
        name: "Classic",
        colors: [
            0x16191e, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
            0x646e80, 0xff8790, 0xb6ea92, 0xffdb91, 0x8bcaff, 0xe49eff, 0x80dae6, 0xffffff,
        ],
    },
    Scheme {
        name: "Nord",
        colors: [
            0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
            0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
        ],
    },
    Scheme {
        name: "Dracula",
        colors: [
            0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
            0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
        ],
    },
    Scheme {
        name: "Daylight",
        colors: [
            0x24292f, 0xb42332, 0x176838, 0x825500, 0x1459ac, 0x7635a3, 0x006b76, 0xd0d7de,
            0x57606a, 0xd1242f, 0x1a7f37, 0x9a6700, 0x0969da, 0x8250df, 0x00838f, 0xffffff,
        ],
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub font: usize,
    pub width: usize,
    pub height: usize,
    pub padding: usize,
    pub fg: u32,
    pub bg: u32,
    pub scheme: usize,
}

impl Theme {
    pub fn load() -> Self {
        let mut theme = Self::new(number("RT_FONT_SIZE", 15));
        theme.padding = number("RT_PADDING", 6).min(64);
        theme.fg = color("RT_FOREGROUND").unwrap_or(theme.fg);
        theme.bg = color("RT_BACKGROUND").unwrap_or(theme.bg);
        theme
    }

    pub fn new(font: usize) -> Self {
        let font = font.clamp(8, 48);
        Self {
            font,
            width: (font * 3).div_ceil(5),
            height: font * 3 / 2,
            padding: 6,
            fg: 0xe7eaf0,
            bg: 0x12151b,
            scheme: 0,
        }
    }

    pub fn palette(self) -> &'static Scheme {
        &SCHEMES[self.scheme]
    }

    pub fn with_font(mut self, font: usize) -> Self {
        let metrics = Self::new(font);
        self.font = metrics.font;
        self.width = metrics.width;
        self.height = metrics.height;
        self
    }

    pub fn grid(self, size: PhysicalSize<u32>) -> (usize, usize) {
        let cells = |pixels: u32, step: usize| {
            ((pixels as usize).saturating_sub(self.padding * 2) / step).clamp(1, u16::MAX as usize)
        };
        (
            cells(size.width, self.width),
            cells(size.height.saturating_sub(BAR_HEIGHT as u32), self.height),
        )
    }

    pub fn pixels(self, cols: usize, rows: usize) -> PhysicalSize<u32> {
        PhysicalSize::new(
            (cols * self.width + 2 * self.padding) as u32,
            (BAR_HEIGHT + rows * self.height + 2 * self.padding) as u32,
        )
    }
}

fn number(name: &str, default: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

fn color(name: &str) -> Option<u32> {
    let value = env::var(name).ok()?;
    let hex = value.trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

impl Scheme {
    pub fn resolve(&self, color: Option<Color>, default: u32) -> u32 {
        match color {
            Some(Color::Standard(c)) => self.colors[c as usize],
            Some(Color::Bright(c)) => self.colors[8 + c as usize],
            Some(Color::Indexed(i)) => self.palette(i),
            Some(Color::Rgb(r, g, b)) => u32::from_be_bytes([0, r, g, b]),
            _ => default,
        }
    }

    fn palette(&self, i: u8) -> u32 {
        match i {
            0..=15 => self.colors[i as usize],
            16..=231 => {
                let level = |v: u8| if v == 0 { 0 } else { 55 + 40 * v };
                let n = i - 16;
                u32::from_be_bytes([0, level(n / 36), level(n / 6 % 6), level(n % 6)])
            }
            _ => u32::from(8 + 10 * (i - 232)) * 0x010101,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_uses_complete_cells_and_two_padding_edges() {
        let t = Theme::new(15);
        let mut size = t.pixels(80, 24);
        assert_eq!(t.grid(size), (80, 24));
        size.width -= 1;
        size.height += t.height as u32;
        assert_eq!(t.grid(size), (79, 25));
        assert_eq!(t.grid(PhysicalSize::new(1, 0)), (1, 1));
    }

    #[test]
    fn palette_boundaries() {
        let palette = |i| SCHEMES[0].palette(i);
        assert_eq!(palette(16), 0);
        assert_eq!(palette(196), 0xff0000);
        assert_eq!(palette(231), 0xffffff);
        assert_eq!(palette(232), 0x080808);
        assert_eq!(palette(255), 0xeeeeee);
    }

    #[test]
    fn schemes_only_remap_the_first_sixteen_colors() {
        let indexed = |i| Some(Color::Indexed(i));
        let scheme = &SCHEMES[2];
        assert_ne!(
            scheme.resolve(indexed(1), 0),
            SCHEMES[0].resolve(indexed(1), 0)
        );
        assert_eq!(scheme.resolve(indexed(9), 0), scheme.colors[9]);
        assert_eq!(scheme.resolve(indexed(196), 0), 0xff0000);
        assert_eq!(scheme.resolve(Some(Color::Rgb(1, 2, 3)), 0), 0x010203);
    }
}
