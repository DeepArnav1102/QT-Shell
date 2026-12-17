use super::{Canvas, TextRenderer, Theme, blend};
use crate::theme::{ACCENT, BAR_HEIGHT};
use crate::workspace::{Split, TAB_HEIGHT};
use winit::dpi::{PhysicalPosition, PhysicalSize};

const ROW: usize = 32;
const PANEL: usize = 178;
const THEMES: usize = 4;

struct Preset {
    name: &'static str,
    colors: (u32, u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dropdown {
    Theme,
    Terminal,
}

#[derive(Clone, Copy)]
pub enum Action {
    Menu,
    NewTab,
    Split(Split),
    Close,
}

const COMMANDS: [(&str, Action); 4] = [
    ("New tab", Action::NewTab),
    ("Split horizontally", Action::Split(Split::Horizontal)),
    ("Split vertically", Action::Split(Split::Vertical)),
    ("Close pane", Action::Close),
];

// On narrow windows show a page of tabs and arrows to neighboring pages.
fn tab_slots(
    width: usize,
    (active, count): (usize, usize),
) -> impl Iterator<Item = (usize, usize, usize, String)> {
    let overflow = count * 88 > width;
    let margin = if overflow { 28 } else { 0 };
    let space = width.saturating_sub(2 * margin);
    let slots = (space / 88).max(1).min(count);
    let start = active / slots * slots;
    let step = (space / slots).min(144);
    let prev = start.checked_sub(1).map(|i| (0, margin, i, "‹".into()));
    let next = (start + slots < count).then(|| {
        (
            width.saturating_sub(margin),
            margin,
            start + slots,
            "›".into(),
        )
    });
    prev.into_iter()
        .chain((start..(start + slots).min(count)).map(move |i| {
            (
                margin + (i - start) * step,
                step,
                i,
                format!("Tab {}", i + 1),
            )
        }))
        .chain(next)
}

pub fn tab_at(x: usize, width: usize, tabs: (usize, usize)) -> Option<usize> {
    tab_slots(width, tabs).find_map(|(left, w, i, _)| (left..left + w).contains(&x).then_some(i))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Toggle(Dropdown),
    Choice(Dropdown, usize),
}

pub struct MenuBar {
    themes: [Preset; THEMES],
    selected_theme: usize,
    open: Option<Dropdown>,
    hover: Option<Button>,
}

impl MenuBar {
    pub fn new(t: Theme) -> Self {
        Self {
            themes: [
                Preset {
                    name: "Default",
                    colors: (t.fg, t.bg),
                },
                Preset {
                    name: "Midnight",
                    colors: (0xd7e3ff, 0x101b33),
                },
                Preset {
                    name: "Forest",
                    colors: (0xd4e8dc, 0x10251f),
                },
                Preset {
                    name: "Paper",
                    colors: (0x282c34, 0xf8f6ef),
                },
            ],
            selected_theme: 0,
            open: None,
            hover: None,
        }
    }

    pub fn minimum_size(t: Theme) -> PhysicalSize<u32> {
        let cell = t.pixels(1, 1);
        let height = BAR_HEIGHT + ROW * THEMES.max(COMMANDS.len()) + 2;
        PhysicalSize::new(
            (104 + PANEL + 6) as u32,
            (cell.height + TAB_HEIGHT as u32).max(height as u32),
        )
    }

    // Share bounds between hit testing and painting.
    fn items(&self) -> impl Iterator<Item = (Button, usize, usize, usize, usize)> {
        use Button::*;
        let bar = [
            (Toggle(Dropdown::Theme), 6, 0, 94, BAR_HEIGHT),
            (Toggle(Dropdown::Terminal), 104, 0, 116, BAR_HEIGHT),
        ];
        bar.into_iter()
            .chain(self.open.into_iter().flat_map(|menu| {
                let (x, count) = match menu {
                    Dropdown::Theme => (6, self.themes.len()),
                    Dropdown::Terminal => (104, COMMANDS.len()),
                };
                (0..count).map(move |i| (Choice(menu, i), x, BAR_HEIGHT + i * ROW, PANEL, ROW))
            }))
    }

    pub fn motion(&mut self, pos: PhysicalPosition<f64>) -> bool {
        let next = self.items().find_map(|(item, x, y, w, h)| {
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

    pub fn press(&mut self, pos: PhysicalPosition<f64>, theme: &mut Theme) -> Option<Action> {
        self.motion(pos);
        let previous = self.open.take();
        match self.hover {
            Some(Button::Toggle(menu)) => self.open = (previous != Some(menu)).then_some(menu),
            Some(Button::Choice(Dropdown::Terminal, i)) => return Some(COMMANDS[i].1),
            Some(Button::Choice(Dropdown::Theme, i)) => {
                self.selected_theme = i;
                (theme.fg, theme.bg) = self.themes[i].colors;
            }
            None if previous.is_none() && pos.y >= BAR_HEIGHT as f64 => return None,
            None => {}
        }
        Some(Action::Menu)
    }

    pub(super) fn draw(
        &self,
        c: &mut Canvas<'_>,
        text: &mut TextRenderer,
        t: Theme,
        tabs: (usize, usize),
    ) {
        let bg = blend(t.fg, t.bg, 14);
        let border = blend(t.fg, t.bg, 56);
        let highlight = blend(t.fg, t.bg, 38);
        c.rect(0, 0, c.width, BAR_HEIGHT - 1, bg);
        c.rect(0, BAR_HEIGHT - 1, c.width, 1, border);
        if tabs.1 > 1 {
            c.rect(0, BAR_HEIGHT, c.width, TAB_HEIGHT, bg);
            c.rect(0, BAR_HEIGHT + TAB_HEIGHT - 1, c.width, 1, border);
            for (x, w, i, label) in tab_slots(c.width, tabs) {
                if i == tabs.0 {
                    c.rect(x, BAR_HEIGHT, w, TAB_HEIGHT, t.bg);
                    c.rect(x, BAR_HEIGHT, w, 2, ACCENT);
                }
                c.rect(x + w.saturating_sub(1), BAR_HEIGHT, 1, TAB_HEIGHT, border);
                c.label(text, &label, x + 10, BAR_HEIGHT + TAB_HEIGHT / 2, t.fg);
            }
        }
        for (button, x, y, w, h) in self.items() {
            let center = y + h / 2;
            let active = self.hover == Some(button)
                || matches!(button, Button::Toggle(menu) if self.open == Some(menu));
            match button {
                Button::Choice(menu, i) => {
                    c.rect(x, y, w, h, border);
                    c.rect(x + 1, y, w - 2, h, if active { highlight } else { bg });
                    c.rect(x, y + h, w, 1, border);
                    let (name, selected) = match menu {
                        Dropdown::Theme => {
                            let (fg, bg) = self.themes[i].colors;
                            c.sample(x + 12, center, fg, bg);
                            (self.themes[i].name, i == self.selected_theme)
                        }
                        Dropdown::Terminal => {
                            c.command_icon(x + 12, center, COMMANDS[i].1, t.fg);
                            (COMMANDS[i].0, false)
                        }
                    };
                    c.label(text, name, x + 44, center, t.fg);
                    if selected {
                        c.label(text, "✓", x + w - 25, center, t.fg);
                    }
                }
                Button::Toggle(menu) => {
                    if active {
                        c.rect(x, 4, w, h - 8, highlight);
                    }
                    match menu {
                        Dropdown::Theme => {
                            c.sample(x + 8, center, t.fg, t.bg);
                            c.label(text, "Theme", x + 30, center, t.fg);
                        }
                        Dropdown::Terminal => {
                            c.label(text, ">_", x + 8, center, t.fg);
                            c.label(text, "Terminal", x + 34, center, t.fg);
                        }
                    }
                    for i in 0..4 {
                        c.rect(x + w - 17 + i, center - 2 + i, 2, 2, t.fg);
                        c.rect(x + w - 11 - i, center - 2 + i, 2, 2, t.fg);
                    }
                }
            }
        }
    }
}

impl Canvas<'_> {
    fn command_icon(&mut self, x: usize, y: usize, action: Action, fg: u32) {
        match action {
            Action::NewTab => {
                self.rect(x + 2, y, 13, 1, fg);
                self.rect(x + 8, y - 6, 1, 13, fg);
            }
            Action::Split(axis) => {
                self.rect(x, y - 6, 17, 1, fg);
                self.rect(x, y + 6, 17, 1, fg);
                self.rect(x, y - 6, 1, 13, fg);
                self.rect(x + 16, y - 6, 1, 13, fg);
                match axis {
                    Split::Horizontal => self.rect(x, y, 17, 1, fg),
                    Split::Vertical => self.rect(x + 8, y - 6, 1, 13, fg),
                }
            }
            Action::Close => {
                for i in 0..11 {
                    self.rect(x + 3 + i, y - 5 + i, 1, 1, fg);
                    self.rect(x + 13 - i, y - 5 + i, 1, 1, fg);
                }
            }
            Action::Menu => {}
        }
    }

    fn sample(&mut self, x: usize, center: usize, fg: u32, bg: u32) {
        self.rect(x, center - 7, 14, 14, blend(fg, bg, 120));
        self.rect(x + 1, center - 6, 6, 12, bg);
        self.rect(x + 7, center - 6, 6, 12, fg);
    }

    fn label(&mut self, text: &mut TextRenderer, label: &str, x: usize, center: usize, fg: u32) {
        for &(dx, dy, alpha) in text.label(label) {
            let (px, py) = (x + dx, center - 10 + dy);
            if px < self.width && py < self.height {
                let p = &mut self.pixels[py * self.stride + px];
                *p = blend(fg, *p, alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_navigation_reaches_every_tab_and_keeps_active_tab_visible() {
        let mut active = 0;
        let mut reached = Vec::new();
        loop {
            let tabs = (active, 12);
            let page: Vec<_> = (0..376).filter_map(|x| tab_at(x, 376, tabs)).collect();
            assert!(page.contains(&active));
            reached.extend(page);
            let Some(next) = tab_at(365, 376, tabs) else {
                break;
            };
            assert!(next > active);
            assert_eq!(tab_at(5, 376, (next, 12)), Some(next - 1));
            active = next;
        }
        reached.sort_unstable();
        reached.dedup();
        assert_eq!(reached, (0..12).collect::<Vec<_>>());
    }

    #[test]
    fn menu_consumes_clicks_and_restores_launch_colors() {
        let mut theme = Theme::new(18);
        theme.bg = 0x112233;
        let mut menu = MenuBar::new(theme);
        let mut click =
            |x, y, theme: &mut Theme| menu.press(PhysicalPosition::new(x, y), theme).is_some();
        assert!(click(40.0, 15.0, &mut theme));
        assert!(click(50.0, 80.0, &mut theme));
        assert_ne!(theme.bg, 0x112233);
        assert!(click(40.0, 15.0, &mut theme));
        assert!(click(40.0, 52.0, &mut theme));
        assert_eq!(theme.bg, 0x112233);
        assert_eq!(theme.font, 18);
        assert!(click(40.0, 15.0, &mut theme));
        assert!(click(410.0, 200.0, &mut theme));
        assert!(!click(410.0, 200.0, &mut theme));
    }
}
