use crate::{
    input,
    renderer::{Renderer, menu::MenuBar},
    selection::Selection,
    session::{self, Input, Session, pty_size},
    theme::{BAR_HEIGHT, Theme},
    window::create_window,
};
use rust_terminal::terminal::Terminal;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    keyboard::{Key, ModifiersState, NamedKey},
    platform::modifier_supplement::KeyEventExtModifierSupplement,
    window::{Window, WindowId},
};

const BLINK: Duration = Duration::from_millis(500);
const SYNC_TIMEOUT: Duration = Duration::from_millis(150);

pub struct App {
    proxy: EventLoopProxy<()>,
    view: Option<View>,
    pub error: Option<Box<dyn std::error::Error>>,
}

impl App {
    pub fn new(proxy: EventLoopProxy<()>) -> Self {
        Self {
            proxy,
            view: None,
            error: None,
        }
    }
}

struct View {
    window: Arc<Window>,
    renderer: Renderer,
    terminal: Terminal,
    theme: Theme,
    menu: MenuBar,
    size: PhysicalSize<u32>,
    blink: bool,
    next_blink: Instant,
    sync_deadline: Option<Instant>,
    session: Session,
    modifiers: ModifiersState,
    selection: Selection,
    pointer: PhysicalPosition<f64>,
    clipboard: Option<arboard::Clipboard>,
    wheel: f64,
}

impl View {
    fn new(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<()>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let command = session::command()?;
        let theme = Theme::load();
        let window = Arc::new(create_window(event_loop, theme)?);
        window.set_ime_allowed(true);
        let renderer = Renderer::new(window.clone(), theme)?;
        let size = window.inner_size();
        let (columns, rows) = theme.grid(size);
        let session = Session::spawn(
            command,
            pty_size(columns, rows, theme.width, theme.height),
            move || {
                let _ = proxy.send_event(());
            },
        )?;
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            terminal: Terminal::new(columns, rows),
            menu: MenuBar::new(theme),
            theme,
            size,
            blink: true,
            next_blink: Instant::now() + BLINK,
            sync_deadline: None,
            session,
            modifiers: ModifiersState::empty(),
            selection: Selection::default(),
            pointer: PhysicalPosition::default(),
            clipboard: None,
            wheel: 0.0,
        })
    }

    fn send(&mut self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        self.session.send(Input::Bytes(bytes));
        self.selection.clear();
        self.terminal.scroll_view(isize::MIN);
        self.blink = true;
        self.next_blink = Instant::now() + BLINK;
        self.window.request_redraw();
    }

    fn scroll(&mut self, distance: isize) {
        self.selection.clear();
        self.terminal.scroll_view(distance);
        self.window.request_redraw();
    }

    fn clipboard(&mut self, paste: bool) -> Result<(), arboard::Error> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new()?);
        }
        if let Some(clipboard) = &mut self.clipboard {
            if paste {
                let text = clipboard.get_text()?;
                self.send(input::paste(&text, self.terminal.bracketed_paste()));
            } else {
                let text = self.selection.text(&self.terminal);
                if !text.is_empty() {
                    clipboard.set_text(text)?;
                }
            }
        }
        Ok(())
    }

    fn update_grid(&mut self, font_changed: bool) {
        if self.size.width == 0 || self.size.height == 0 {
            return;
        }
        let (columns, rows) = self.theme.grid(self.size);
        let resized = self.terminal.size() != (columns, rows);
        if resized {
            self.terminal.resize(columns, rows);
        }
        if resized || font_changed {
            self.selection.clear();
            self.selection
                .motion(self.pointer, self.theme, &self.terminal);
            self.session.send(Input::Resize(pty_size(
                columns,
                rows,
                self.theme.width,
                self.theme.height,
            )));
        }
        self.window.request_redraw();
    }

    fn apply_theme(&mut self, theme: Theme) {
        let font_changed = theme.font != self.theme.font;
        if theme != self.theme {
            self.theme = theme;
            self.renderer.set_theme(theme);
        }
        if font_changed {
            self.window
                .set_min_inner_size(Some(MenuBar::minimum_size(theme)));
            self.update_grid(true);
        } else {
            self.window.request_redraw();
        }
    }

    fn key(&mut self, event: &KeyEvent) {
        let key = &event.logical_key;
        if self.menu.close() {
            self.window.request_redraw();
            if *key == Key::Named(NamedKey::Escape) {
                return;
            }
        }
        if self.modifiers == ModifiersState::SHIFT
            && let Some(step) = input::zoom_step(key, &event.key_without_modifiers())
        {
            return self.apply_theme(
                self.theme
                    .with_font(self.theme.font.saturating_add_signed(step)),
            );
        }
        if self.modifiers == (ModifiersState::CONTROL | ModifiersState::SHIFT)
            && let Key::Character(c) = key
            && (c.eq_ignore_ascii_case("c") || c.eq_ignore_ascii_case("v"))
        {
            if let Err(e) = self.clipboard(c.eq_ignore_ascii_case("v")) {
                eprintln!("Clipboard unavailable: {e}");
            }
            return;
        }
        if self.modifiers == ModifiersState::SHIFT && !self.terminal.alternate() {
            let page = (self.terminal.size().1 as isize - 1).max(1);
            match key {
                Key::Named(NamedKey::PageUp) => return self.scroll(page),
                Key::Named(NamedKey::PageDown) => return self.scroll(-page),
                Key::Named(NamedKey::Home) => return self.scroll(isize::MAX),
                Key::Named(NamedKey::End) => return self.scroll(isize::MIN),
                _ => {}
            }
        }
        self.send(input::encode(
            key,
            event.text.as_deref(),
            self.modifiers,
            self.terminal.application_cursor(),
        ));
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match View::new(event_loop, self.proxy.clone()) {
            Ok(view) => self.view = Some(view),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, (): ()) {
        let Some(view) = &mut self.view else { return };
        if let Ok(event) = view.session.output.try_recv() {
            match event {
                Ok(bytes) => {
                    let selected: Vec<_> = view
                        .selection
                        .ranges(&view.terminal)
                        .filter_map(|(r, _)| Some((r, view.terminal.line(r)?.clone())))
                        .collect();
                    let was_synchronized = view.terminal.synchronized();
                    let replies = view.terminal.write_output(&bytes);
                    if selected.iter().any(|(r, old)| {
                        view.terminal
                            .line(*r)
                            .is_none_or(|line| !std::rc::Rc::ptr_eq(old, line))
                    }) {
                        view.selection.clear();
                    }
                    if !replies.is_empty() {
                        view.session.send(Input::Bytes(replies));
                    }
                    // Keep processing PTY replies during a synchronized frame.
                    // A missing end marker must never leave the display frozen.
                    if !view.terminal.synchronized() {
                        view.sync_deadline = None;
                    } else if !was_synchronized {
                        view.sync_deadline = Some(Instant::now() + SYNC_TIMEOUT);
                    }
                    if view.sync_deadline.is_none() {
                        view.window.request_redraw();
                    }
                }
                Err(e) => {
                    self.error = Some(format!("PTY I/O failed: {e}").into());
                    event_loop.exit();
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = &mut self.view else { return };
        match view.session.status() {
            Ok(None) => {}
            Ok(Some(status)) => {
                if !status.success() {
                    self.error = Some(format!("Terminal child: {status}").into());
                }
                event_loop.exit();
                return;
            }
            Err(e) => {
                self.error = Some(e.into());
                event_loop.exit();
                return;
            }
        }
        let now = Instant::now();
        if now >= view.next_blink {
            view.blink = !view.blink;
            view.next_blink = now + BLINK;
            view.window.request_redraw();
        }
        let mut wake = view.next_blink;
        if let Some(deadline) = view.sync_deadline {
            if now >= deadline {
                view.sync_deadline = None;
                view.window.request_redraw();
            } else {
                wake = wake.min(deadline);
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.view else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                view.size = size;
                view.update_grid(false);
            }
            WindowEvent::ModifiersChanged(mods) => view.modifiers = mods.state(),
            WindowEvent::Focused(false) => {
                view.modifiers = ModifiersState::empty();
                view.selection.mouse(false);
                if view.menu.close() {
                    view.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                view.pointer = position;
                view.selection.motion(position, view.theme, &view.terminal);
                if view.menu.motion(position) || view.selection.dragging {
                    view.window.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                view.pointer = PhysicalPosition::new(-1.0, -1.0);
                if view.menu.motion(view.pointer) {
                    view.window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let mut theme = view.theme;
                if state == ElementState::Pressed && view.menu.press(view.pointer, &mut theme) {
                    view.apply_theme(theme);
                    return;
                }
                view.selection.mouse(state == ElementState::Pressed);
                view.window.request_redraw();
            }
            WindowEvent::MouseWheel { delta, .. }
                if !view.terminal.alternate()
                    && !view.menu.is_open()
                    && view.pointer.y >= BAR_HEIGHT as f64 =>
            {
                view.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y) * 3.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y / view.theme.height as f64,
                };
                let distance = view.wheel.trunc() as isize;
                if distance != 0 {
                    view.wheel -= distance as f64;
                    view.scroll(distance);
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => view.send(text.into_bytes()),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                view.key(&event);
            }
            WindowEvent::RedrawRequested if view.sync_deadline.is_none() => {
                if let Err(e) = view.renderer.render(
                    &view.terminal,
                    view.size,
                    view.blink,
                    &view.selection,
                    &view.menu,
                ) {
                    eprintln!("Could not present terminal frame: {e}");
                }
            }
            _ => {}
        }
    }
}
