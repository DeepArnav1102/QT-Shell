use super::{Canvas, TextRenderer, Theme, blend};
use crate::theme::{BAR_HEIGHT, SCHEMES, Scheme};
use winit::dpi::{PhysicalPosition, PhysicalSize};

const ROW: usize = 32;
const PANEL: usize = 178;
const THEMES: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dropdown {
    Theme,
    Scheme,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Toggle(Dropdown),
    Choice(Dropdown, usize),
    Zoom(isize),
}

pub struct MenuBar {
    themes: [(&'static str, u32, u32); THEMES],
    initial_font: usize,
    open: Option<Dropdown>,
    hover: Option<Button>,
}

impl MenuBar {
    pub fn new(t: Theme) -> Self {
        Self {
            themes: [
                ("Default", t.fg, t.bg),
                ("Midnight", 0xd7e3ff, 0x101b33),
                ("Forest", 0xd4e8dc, 0x10251f),
                ("Paper", 0x282c34, 0xf8f6ef),
            ],
            initial_font: t.font,
            open: None,
            hover: None,
        }
    }

    pub fn minimum_size(t: Theme) -> PhysicalSize<u32> {
        let cell = t.pixels(1, 1);
        let height = BAR_HEIGHT + ROW * THEMES.max(SCHEMES.len()) + 2;
        PhysicalSize::new(372, cell.height.max(height as u32))
    }

    // Share bounds between hit testing and painting, including the right-aligned zoom group.
    fn items(&self, width: usize) -> impl Iterator<Item = (Button, usize, usize, usize, usize)> {
        use Button::*;
        let right = width.saturating_sub(114);
        let bar = [
            (Toggle(Dropdown::Theme), 6, 0, 94, BAR_HEIGHT),
            (Toggle(Dropdown::Scheme), 104, 0, 146, BAR_HEIGHT),
            (Zoom(-1), right, 0, 30, BAR_HEIGHT),
            (Zoom(0), right + 30, 0, 48, BAR_HEIGHT),
            (Zoom(1), right + 78, 0, 30, BAR_HEIGHT),
        ];
        bar.into_iter()
            .chain(self.open.into_iter().flat_map(|menu| {
                let (x, count) = match menu {
                    Dropdown::Theme => (6, THEMES),
                    Dropdown::Scheme => (104, SCHEMES.len()),
                };
                (0..count).map(move |i| (Choice(menu, i), x, BAR_HEIGHT + i * ROW, PANEL, ROW))
            }))
    }

    pub fn motion(&mut self, pos: PhysicalPosition<f64>, width: u32) -> bool {
        let next = self.items(width as usize).find_map(|(item, x, y, w, h)| {
            ((x as f64..(x + w) as f64).contains(&pos.x)
                && (y as f64..(y + h) as f64).contains(&pos.y))
            .then_some(item)
        });
        let changed = self.hover != next;
        self.hover = next;
        changed
    }

    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn press(&mut self, pos: PhysicalPosition<f64>, width: u32, theme: &mut Theme) -> bool {
        self.motion(pos, width);
        let previous = self.open.take();
        match self.hover {
            Some(Button::Toggle(menu)) => self.open = (previous != Some(menu)).then_some(menu),
            Some(Button::Choice(Dropdown::Theme, i)) => {
                (_, theme.fg, theme.bg) = self.themes[i];
            }
            Some(Button::Choice(Dropdown::Scheme, i)) => theme.scheme = &SCHEMES[i],
            Some(Button::Zoom(step)) => {
                let font = if step == 0 {
                    self.initial_font
                } else {
                    theme.font.saturating_add_signed(step)
                };
                *theme = theme.with_font(font);
            }
            None => return previous.is_some() || pos.y < BAR_HEIGHT as f64,
        }
        true
    }

    pub(super) fn draw(&self, c: &mut Canvas<'_>, text: &mut TextRenderer, t: Theme) {
        let bg = blend(t.fg, t.bg, 14);
        let border = blend(t.fg, t.bg, 56);
        let highlight = blend(t.fg, t.bg, 38);
        c.rect(0, 0, c.width, BAR_HEIGHT - 1, bg);
        c.rect(0, BAR_HEIGHT - 1, c.width, 1, border);
        for (button, x, y, w, h) in self.items(c.width) {
            let center = y + h / 2;
            let active = self.hover == Some(button)
                || matches!(button, Button::Toggle(menu) if self.open == Some(menu));
            if let Button::Choice(menu, i) = button {
                c.rect(x, y, w, h, border);
                c.rect(x + 1, y, w - 2, h, if active { highlight } else { bg });
                c.rect(x, y + h, w, 1, border);
                let (name, selected) = match menu {
                    Dropdown::Theme => {
                        let (name, fg, bg) = self.themes[i];
                        c.sample(x + 12, center, fg, bg);
                        (name, (fg, bg) == (t.fg, t.bg))
                    }
                    Dropdown::Scheme => {
                        let scheme = &SCHEMES[i];
                        c.swatch(x + 12, center, scheme);
                        (scheme.name, scheme.name == t.scheme.name)
                    }
                };
                c.label(text, name, x + 44, center, t.fg);
                if selected {
                    c.label(text, "✓", x + w - 25, center, t.fg);
                }
                continue;
            }
            if active {
                c.rect(x, 4, w, h - 8, highlight);
            }
            match button {
                Button::Toggle(menu) => {
                    match menu {
                        Dropdown::Theme => {
                            c.sample(x + 8, center, t.fg, t.bg);
                            c.label(text, "Theme", x + 30, center, t.fg);
                        }
                        Dropdown::Scheme => {
                            c.swatch(x + 8, center, t.scheme);
                            c.label(text, "Color scheme", x + 36, center, t.fg);
                        }
                    }
                    for i in 0..4 {
                        c.rect(x + w - 17 + i, center - 2 + i, 2, 2, t.fg);
                        c.rect(x + w - 11 - i, center - 2 + i, 2, 2, t.fg);
                    }
                }
                Button::Zoom(0) => {
                    let label = format!("{} px", t.font);
                    c.label(
                        text,
                        &label,
                        x + if t.font < 10 { 11 } else { 7 },
                        center,
                        t.fg,
                    );
                }
                Button::Zoom(step) => {
                    c.rect(x + 10, center - 1, 10, 2, t.fg);
                    if step > 0 {
                        c.rect(x + 14, center - 5, 2, 10, t.fg);
                    }
                }
                Button::Choice(..) => unreachable!(),
            }
        }
    }
}

impl Canvas<'_> {
    fn sample(&mut self, x: usize, center: usize, fg: u32, bg: u32) {
        self.rect(x, center - 7, 14, 14, blend(fg, bg, 120));
        self.rect(x + 1, center - 6, 6, 12, bg);
        self.rect(x + 7, center - 6, 6, 12, fg);
    }

    fn swatch(&mut self, x: usize, center: usize, scheme: &Scheme) {
        for i in 0..5 {
            self.rect(x + i * 4, center - 6, 4, 12, scheme.colors[i + 1]);
        }
    }

    fn label(&mut self, text: &mut TextRenderer, label: &str, x: usize, center: usize, fg: u32) {
        for &(dx, dy, alpha) in text.label(label) {
            let (px, py) = (x + dx, center - 10 + dy);
            if px < self.width && py < self.height {
                let p = &mut self.pixels[py * self.width + px];
                *p = blend(fg, *p, alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_consumes_clicks_and_keeps_settings_independent() {
        let mut theme = Theme::new(18);
        theme.bg = 0x112233;
        let mut menu = MenuBar::new(theme);
        let mut click =
            |x, y, theme: &mut Theme| menu.press(PhysicalPosition::new(x, y), 732, theme);
        assert!(click(40.0, 15.0, &mut theme));
        assert!(click(50.0, 80.0, &mut theme));
        assert_ne!(theme.bg, 0x112233);
        assert!(click(150.0, 15.0, &mut theme));
        assert!(click(155.0, 114.0, &mut theme));
        assert_eq!(theme.scheme.name, "Dracula");
        assert!(click(710.0, 16.0, &mut theme));
        assert_eq!(theme.font, 19);
        assert!(click(40.0, 15.0, &mut theme));
        assert!(click(40.0, 52.0, &mut theme));
        assert_eq!(theme.bg, 0x112233);
        assert_eq!(theme.font, 19);
        assert_eq!(theme.scheme.name, "Dracula");
        assert!(click(670.0, 16.0, &mut theme));
        assert_eq!(theme.font, 18);
        assert!(click(40.0, 15.0, &mut theme));
        assert!(click(410.0, 200.0, &mut theme));
        assert!(!click(410.0, 200.0, &mut theme));
    }
}
