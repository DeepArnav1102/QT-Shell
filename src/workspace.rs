use crate::{
    selection::Selection,
    session::{self, Input, Session, pty_size},
    theme::{BAR_HEIGHT, Theme},
};
use portable_pty::CommandBuilder;
use rust_terminal::terminal::Terminal;
use std::{
    cmp::Reverse,
    collections::BTreeMap,
    time::{Duration, Instant},
};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event_loop::EventLoopProxy,
    keyboard::NamedKey,
};

pub type Id = usize;
type Error = Box<dyn std::error::Error>;
pub const TAB_HEIGHT: usize = 30;
const DIVIDER: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    fn body(size: PhysicalSize<u32>, tabs: usize) -> Self {
        let y = BAR_HEIGHT + if tabs > 1 { TAB_HEIGHT } else { 0 };
        Self {
            x: 0,
            y,
            w: size.width as usize,
            h: (size.height as usize).saturating_sub(y),
        }
    }

    fn split(self, axis: Split) -> [Self; 2] {
        let mut a = self;
        let mut b = self;
        match axis {
            Split::Horizontal => {
                let space = self.h.saturating_sub(DIVIDER);
                a.h = space / 2;
                b.h = space - a.h;
                b.y += self.h - b.h;
            }
            Split::Vertical => {
                let space = self.w.saturating_sub(DIVIDER);
                a.w = space / 2;
                b.w = space - a.w;
                b.x += self.w - b.w;
            }
        }
        [a, b]
    }

    fn contains(self, p: PhysicalPosition<f64>) -> bool {
        (self.x as f64..(self.x + self.w) as f64).contains(&p.x)
            && (self.y as f64..(self.y + self.h) as f64).contains(&p.y)
    }

    // Only cross the requested divider. Prefer the longest shared edge, then
    // the closest center; equal candidates keep their top-to-bottom/left-to-right order.
    fn neighbor(self, arrow: NamedKey, panes: impl Iterator<Item = (Id, Rect)>) -> Option<Id> {
        panes
            .filter_map(|(id, other)| {
                if other.w == 0 || other.h == 0 {
                    return None;
                }
                let (a, b, c, d) = match arrow {
                    NamedKey::ArrowLeft if other.x + other.w + DIVIDER == self.x => {
                        (self.y, self.y + self.h, other.y, other.y + other.h)
                    }
                    NamedKey::ArrowRight if self.x + self.w + DIVIDER == other.x => {
                        (self.y, self.y + self.h, other.y, other.y + other.h)
                    }
                    NamedKey::ArrowUp if other.y + other.h + DIVIDER == self.y => {
                        (self.x, self.x + self.w, other.x, other.x + other.w)
                    }
                    NamedKey::ArrowDown if self.y + self.h + DIVIDER == other.y => {
                        (self.x, self.x + self.w, other.x, other.x + other.w)
                    }
                    _ => return None,
                };
                let overlap = b.min(d).saturating_sub(a.max(c));
                (overlap > 0).then_some((id, Reverse(overlap), (a + b).abs_diff(c + d)))
            })
            .min_by_key(|&(_, overlap, distance)| (overlap, distance))
            .map(|(id, ..)| id)
    }
}

// Store topology rather than pixel positions so nested splits survive resizes.
enum Layout {
    Leaf(Id),
    Pair(Split, Box<[Layout; 2]>),
}

impl Layout {
    fn visit(&self, rect: Rect, f: &mut impl FnMut(Id, Rect)) {
        match self {
            Self::Leaf(id) => f(*id, rect),
            Self::Pair(axis, children) => {
                let [a, b] = rect.split(*axis);
                children[0].visit(a, f);
                children[1].visit(b, f);
            }
        }
    }

    fn split(&mut self, target: Id, axis: Split, new: Id) -> bool {
        match self {
            Self::Leaf(id) if *id == target => {
                *self = Self::Pair(axis, Box::new([Self::Leaf(target), Self::Leaf(new)]));
                true
            }
            Self::Leaf(_) => false,
            Self::Pair(_, children) => children.iter_mut().any(|c| c.split(target, axis, new)),
        }
    }

    fn first(&self) -> Id {
        match self {
            Self::Leaf(id) => *id,
            Self::Pair(_, children) => children[0].first(),
        }
    }

    // Collapse the parent of a removed leaf and return its nearest surviving pane.
    fn remove_child(&mut self, id: Id) -> Option<Id> {
        let Self::Pair(_, children) = self else {
            return None;
        };
        for i in 0..2 {
            if matches!(children[i], Self::Leaf(n) if n == id) {
                *self = std::mem::replace(&mut children[1 - i], Self::Leaf(id));
                return Some(self.first());
            }
        }
        children.iter_mut().find_map(|child| child.remove_child(id))
    }
}

struct Tab {
    layout: Layout,
    focus: Id,
}

pub struct Pane {
    pub rect: Rect,
    pub terminal: Terminal,
    pub session: Session,
    pub selection: Selection,
    pub sync_deadline: Option<Instant>,
    pub wheel: f64,
}

impl Pane {
    fn spawn(
        id: Id,
        cmd: CommandBuilder,
        rect: Rect,
        theme: Theme,
        proxy: EventLoopProxy<Id>,
    ) -> Result<Self, Error> {
        let (cols, rows) = theme.grid(rect.w, rect.h);
        let session = Session::spawn(
            cmd,
            pty_size(cols, rows, theme.width, theme.height),
            move || {
                let _ = proxy.send_event(id);
            },
        )?;
        Ok(Self {
            rect,
            session,
            terminal: Terminal::new(cols, rows),
            selection: Selection::default(),
            sync_deadline: None,
            wheel: 0.0,
        })
    }

    fn resize(&mut self, rect: Rect, theme: Theme, font_changed: bool) {
        self.rect = rect;
        if rect.w == 0 || rect.h == 0 {
            return;
        }
        let (cols, rows) = theme.grid(rect.w, rect.h);
        if self.terminal.size() != (cols, rows) || font_changed {
            self.selection.clear();
            self.terminal.resize(cols, rows);
            self.session.send(Input::Resize(pty_size(
                cols,
                rows,
                theme.width,
                theme.height,
            )));
        }
    }

    pub fn motion(&mut self, pos: PhysicalPosition<f64>, theme: Theme) {
        let local = PhysicalPosition::new(pos.x - self.rect.x as f64, pos.y - self.rect.y as f64);
        self.selection.motion(local, theme, &self.terminal);
    }

    pub fn output(&mut self, bytes: &[u8]) {
        let selected: Vec<_> = self
            .selection
            .ranges(&self.terminal)
            .filter_map(|(r, _)| Some((r, self.terminal.line(r)?.clone())))
            .collect();
        let was_synchronized = self.terminal.synchronized();
        let replies = self.terminal.write_output(bytes);
        if selected.iter().any(|(r, old)| {
            self.terminal
                .line(*r)
                .is_none_or(|line| !std::rc::Rc::ptr_eq(old, line))
        }) {
            self.selection.clear();
        }
        if !replies.is_empty() {
            self.session.send(Input::Bytes(replies));
        }
        if !self.terminal.synchronized() {
            self.sync_deadline = None;
        } else if !was_synchronized {
            self.sync_deadline = Some(Instant::now() + Duration::from_millis(150));
        }
    }
}

pub struct Workspace {
    pub panes: BTreeMap<Id, Pane>,
    pub visible: Vec<Id>,
    tabs: Vec<Tab>,
    active: usize,
    next: Id,
    proxy: EventLoopProxy<Id>,
}

impl Workspace {
    pub fn new(
        proxy: EventLoopProxy<Id>,
        cmd: CommandBuilder,
        size: PhysicalSize<u32>,
        theme: Theme,
    ) -> Result<Self, Error> {
        let first = Pane::spawn(0, cmd, Rect::body(size, 1), theme, proxy.clone())?;
        Ok(Self {
            panes: BTreeMap::from([(0, first)]),
            visible: vec![0],
            tabs: vec![Tab {
                layout: Layout::Leaf(0),
                focus: 0,
            }],
            active: 0,
            next: 1,
            proxy,
        })
    }

    pub fn tabs(&self) -> (usize, usize) {
        (self.active, self.tabs.len())
    }

    pub fn focus(&self) -> Id {
        self.tabs[self.active].focus
    }

    pub fn focused(&mut self) -> &mut Pane {
        self.panes.get_mut(&self.focus()).unwrap()
    }

    pub fn hit(&self, pos: PhysicalPosition<f64>) -> Option<Id> {
        self.visible
            .iter()
            .copied()
            .find(|id| self.panes[id].rect.contains(pos))
    }

    pub fn select_pane(&mut self, id: Id) {
        self.focused().selection.mouse(false);
        self.tabs[self.active].focus = id;
    }

    pub fn move_focus(&mut self, arrow: NamedKey) {
        let current = self.panes[&self.focus()].rect;
        let panes = self.visible.iter().map(|&id| (id, self.panes[&id].rect));
        if let Some(id) = current.neighbor(arrow, panes) {
            self.select_pane(id);
        }
    }

    pub fn select_tab(&mut self, index: usize) {
        self.focused().selection.mouse(false);
        self.active = index;
    }

    pub fn open(
        &mut self,
        split: Option<Split>,
        size: PhysicalSize<u32>,
        theme: Theme,
    ) -> Result<(), Error> {
        let rect = if let Some(axis) = split {
            let [a, b] = self.focused().rect.split(axis);
            if a.w < 2 * theme.padding + theme.width || a.h < 2 * theme.padding + theme.height {
                return Err("pane too small to split".into());
            }
            b
        } else {
            Rect::body(size, self.tabs.len() + 1)
        };
        // Only change the layout once the new shell has started.
        let id = self.next;
        let pane = Pane::spawn(id, session::shell()?, rect, theme, self.proxy.clone())?;
        self.next += 1;
        self.panes.insert(id, pane);
        self.focused().selection.mouse(false);
        if let Some(axis) = split {
            let tab = &mut self.tabs[self.active];
            tab.layout.split(tab.focus, axis, id);
            tab.focus = id;
        } else {
            self.active = self.tabs.len();
            self.tabs.push(Tab {
                layout: Layout::Leaf(id),
                focus: id,
            });
        }
        Ok(())
    }

    pub fn close(&mut self, id: Id) {
        self.panes.remove(&id);
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if matches!(tab.layout, Layout::Leaf(n) if n == id) {
                self.tabs.remove(i);
                if self.active > i || self.active == self.tabs.len() {
                    self.active = self.active.saturating_sub(1);
                }
                break;
            }
            if let Some(neighbor) = tab.layout.remove_child(id) {
                if tab.focus == id {
                    tab.focus = neighbor;
                }
                break;
            }
        }
    }

    pub fn arrange(&mut self, size: PhysicalSize<u32>, theme: Theme, font_changed: bool) {
        let body = Rect::body(size, self.tabs.len());
        self.visible.clear();
        for (i, tab) in self.tabs.iter().enumerate() {
            tab.layout.visit(body, &mut |id, rect| {
                self.panes
                    .get_mut(&id)
                    .unwrap()
                    .resize(rect, theme, font_changed);
                if i == self.active {
                    self.visible.push(id);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_cross_only_the_adjacent_divider_in_nested_splits() {
        use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
        let mut layout = Layout::Leaf(0);
        layout.split(0, Split::Vertical, 1);
        layout.split(1, Split::Horizontal, 2);
        layout.split(2, Split::Vertical, 3);
        let mut panes = Vec::new();
        // Equal-size neighbors on both axes exercise the top/left tie break.
        layout.visit(
            Rect::body(PhysicalSize::new(730, 576), 2),
            &mut |id, rect| {
                panes.push((id, rect));
            },
        );
        let next = |i: usize, arrow| panes[i].1.neighbor(arrow, panes.iter().copied());
        assert_eq!(next(0, ArrowLeft), None);
        assert_eq!(next(0, ArrowRight), Some(1));
        assert_eq!(next(1, ArrowDown), Some(2));
        assert_eq!(next(2, ArrowRight), Some(3));
        assert_eq!(next(3, ArrowUp), Some(1));
        assert_eq!(next(3, ArrowLeft), Some(2));
        assert_eq!(next(2, ArrowLeft), Some(0));
        assert_eq!(next(1, ArrowRight), None);
        assert_eq!(next(3, ArrowDown), None);

        // An odd number of available pixels gives the right pane a longer edge.
        let mut resized = Vec::new();
        layout.visit(
            Rect::body(PhysicalSize::new(732, 576), 2),
            &mut |id, rect| {
                resized.push((id, rect));
            },
        );
        assert_eq!(
            resized[1].1.neighbor(ArrowDown, resized.into_iter()),
            Some(3)
        );
    }

    #[test]
    fn nested_splits_route_hits_and_expand_the_surviving_subtree() {
        let body = Rect::body(PhysicalSize::new(733, 577), 2);
        let mut layout = Layout::Leaf(10);
        layout.split(10, Split::Vertical, 11);
        layout.split(11, Split::Horizontal, 12);
        let panes = |layout: &Layout| {
            let mut results = BTreeMap::new();
            layout.visit(body, &mut |id, rect| {
                results.insert(id, rect);
            });
            results
        };
        let regions = panes(&layout);
        let hit = |x, y| {
            regions
                .iter()
                .find_map(|(&id, r)| r.contains(PhysicalPosition::new(x, y)).then_some(id))
        };
        assert_eq!(hit(12., 50.), None); // tab strip
        assert_eq!(hit(12., 570.), Some(10));
        assert_eq!(hit(365., 100.), None); // divider
        assert_eq!(hit(732., 70.), Some(11));
        assert_eq!(hit(732., 576.), Some(12));
        assert_eq!(layout.remove_child(10), Some(11));
        assert_eq!(panes(&layout)[&12].w, body.w);
        assert_eq!(layout.remove_child(11), Some(12));
        assert_eq!(panes(&layout)[&12], body);
    }
}
