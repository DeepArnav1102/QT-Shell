use crate::{
    branding, input,
    renderer::{
        Renderer,
        menu::{Action, MenuBar, tab_at},
    },
    session::{self, Input},
    theme::{BAR_HEIGHT, Theme},
    window::create_window,
    workspace::{Id, TAB_HEIGHT, Workspace},
};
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

pub struct App {
    proxy: EventLoopProxy<Id>,
    view: Option<View>,
    pub error: Option<Box<dyn std::error::Error>>,
}

impl App {
    pub fn new(proxy: EventLoopProxy<Id>) -> Self {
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
    workspace: Workspace,
    theme: Theme,
    menu: MenuBar,
    size: PhysicalSize<u32>,
    blink: bool,
    next_blink: Instant,
    modifiers: ModifiersState,
    pointer: PhysicalPosition<f64>,
    clipboard: Option<arboard::Clipboard>,
}

impl View {
    fn new(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<Id>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (command, welcome) = session::command()?;
        let theme = Theme::load();
        let window = Arc::new(create_window(event_loop, theme)?);
        window.set_ime_allowed(true);
        let renderer = Renderer::new(window.clone(), theme)?;
        let size = window.inner_size();
        let mut workspace = Workspace::new(proxy, command, size, theme)?;
        if welcome {
            let pane = workspace.focused();
            let banner = branding::banner(pane.terminal.size().0);
            pane.terminal.write_output(&banner);
        }
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            workspace,
            menu: MenuBar::new(theme),
            theme,
            size,
            blink: true,
            next_blink: Instant::now() + BLINK,
            modifiers: ModifiersState::empty(),
            pointer: PhysicalPosition::default(),
            clipboard: None,
        })
    }

    fn send(&mut self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        let pane = self.workspace.focused();
        pane.session.send(Input::Bytes(bytes));
        pane.selection.clear();
        pane.terminal.scroll_view(isize::MIN);
        self.blink = true;
        self.next_blink = Instant::now() + BLINK;
        self.window.request_redraw();
    }

    fn scroll(&mut self, distance: isize) {
        let pane = self.workspace.focused();
        pane.selection.clear();
        pane.terminal.scroll_view(distance);
        self.window.request_redraw();
    }

    fn clipboard(&mut self, paste: bool) -> Result<(), arboard::Error> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new()?);
        }
        if let Some(clipboard) = &mut self.clipboard {
            let pane = self.workspace.focused();
            if paste {
                let text = clipboard.get_text()?;
                let bytes = input::paste(&text, pane.terminal.bracketed_paste());
                self.send(bytes);
            } else {
                let text = pane.selection.text(&pane.terminal);
                if !text.is_empty() {
                    clipboard.set_text(text)?;
                }
            }
        }
        Ok(())
    }

    fn arrange(&mut self, font_changed: bool) {
        self.workspace.arrange(self.size, self.theme, font_changed);
        self.renderer.invalidate();
        self.blink = true;
        self.window.request_redraw();
    }

    fn action(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        match action {
            Action::Menu => return,
            Action::Close if self.workspace.panes.len() == 1 => return event_loop.exit(),
            Action::Close => self.workspace.close(self.workspace.focus()),
            Action::NewTab | Action::Split(_) => {
                let split = match action {
                    Action::Split(axis) => Some(axis),
                    _ => None,
                };
                if let Err(e) = self.workspace.open(split, self.size, self.theme) {
                    eprintln!("Could not open terminal: {e}");
                    self.window.request_redraw();
                    return;
                }
            }
        }
        self.arrange(false);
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
            self.arrange(true);
        } else {
            self.window.request_redraw();
        }
    }

    fn key(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) {
        let key = &event.logical_key;
        if self.menu.close() {
            self.window.request_redraw();
            if *key == Key::Named(NamedKey::Escape) {
                return;
            }
        }
        if self.modifiers == ModifiersState::ALT
            && self.workspace.visible.len() > 1
            && let Key::Named(
                arrow @ (NamedKey::ArrowLeft
                | NamedKey::ArrowRight
                | NamedKey::ArrowUp
                | NamedKey::ArrowDown),
            ) = key
        {
            self.workspace.move_focus(*arrow);
            self.blink = true;
            self.next_blink = Instant::now() + BLINK;
            self.window.request_redraw();
            return;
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
        {
            match c.to_ascii_lowercase().as_str() {
                "t" | "w" => {
                    if !event.repeat {
                        let action = if c.eq_ignore_ascii_case("t") {
                            Action::NewTab
                        } else {
                            Action::Close
                        };
                        self.action(action, event_loop);
                    }
                    return;
                }
                "c" | "v" => {
                    if let Err(e) = self.clipboard(c.eq_ignore_ascii_case("v")) {
                        eprintln!("Clipboard unavailable: {e}");
                    }
                    return;
                }
                _ => {}
            }
        }
        let (active, count) = self.workspace.tabs();
        if count > 1
            && self.modifiers == ModifiersState::CONTROL
            && let Key::Named(k @ (NamedKey::PageUp | NamedKey::PageDown)) = key
        {
            let step = if *k == NamedKey::PageUp { count - 1 } else { 1 };
            self.workspace.select_tab((active + step) % count);
            self.arrange(false);
            return;
        }
        let terminal = &self.workspace.focused().terminal;
        if self.modifiers == ModifiersState::SHIFT && !terminal.alternate() {
            let page = (terminal.size().1 as isize - 1).max(1);
            match key {
                Key::Named(NamedKey::PageUp) => return self.scroll(page),
                Key::Named(NamedKey::PageDown) => return self.scroll(-page),
                Key::Named(NamedKey::Home) => return self.scroll(isize::MAX),
                Key::Named(NamedKey::End) => return self.scroll(isize::MIN),
                _ => {}
            }
        }
        let bytes = input::encode(
            key,
            event.text.as_deref(),
            self.modifiers,
            terminal.application_cursor(),
        );
        self.send(bytes);
    }

    fn press(&mut self, event_loop: &ActiveEventLoop) {
        let mut theme = self.theme;
        if let Some(action) = self.menu.press(self.pointer, &mut theme) {
            if matches!(action, Action::Menu) {
                self.apply_theme(theme);
            } else {
                self.action(action, event_loop);
            }
            return;
        }
        let tabs = self.workspace.tabs();
        if tabs.1 > 1 && self.pointer.y < (BAR_HEIGHT + TAB_HEIGHT) as f64 {
            if let Some(index) = tab_at(self.pointer.x as usize, self.size.width as usize, tabs) {
                self.workspace.select_tab(index);
                self.arrange(false);
            }
        } else if let Some(id) = self.workspace.hit(self.pointer) {
            self.workspace.select_pane(id);
            let pane = self.workspace.focused();
            pane.motion(self.pointer, self.theme);
            pane.selection.mouse(true);
            self.blink = true;
            self.window.request_redraw();
        }
    }
}

impl ApplicationHandler<Id> for App {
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

    fn user_event(&mut self, event_loop: &ActiveEventLoop, id: Id) {
        let Some(view) = &mut self.view else { return };
        // A wake-up may outlive a closed pane. IDs are never reused.
        let Some(pane) = view.workspace.panes.get_mut(&id) else {
            return;
        };
        if let Ok(event) = pane.session.output.try_recv() {
            match event {
                Ok(bytes) => {
                    pane.output(&bytes);
                    if pane.sync_deadline.is_none() && view.workspace.visible.contains(&id) {
                        view.window.request_redraw();
                    }
                }
                Err(e) if view.workspace.panes.len() == 1 => {
                    self.error = Some(format!("PTY I/O failed: {e}").into());
                    event_loop.exit();
                }
                Err(e) => {
                    eprintln!("Pane PTY I/O failed: {e}");
                    view.workspace.close(id);
                    view.arrange(false);
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = &mut self.view else { return };
        let now = Instant::now();
        if now >= view.next_blink {
            view.blink = !view.blink;
            view.next_blink = now + BLINK;
            view.window.request_redraw();
        }
        let mut wake = view.next_blink;
        let mut exited = Vec::new();
        for (&id, pane) in &mut view.workspace.panes {
            if let Some(deadline) = pane.sync_deadline {
                if now >= deadline {
                    pane.sync_deadline = None;
                    view.window.request_redraw();
                } else {
                    wake = wake.min(deadline);
                }
            }
            let error = match pane.session.status() {
                Ok(None) => continue,
                Ok(Some(status)) => {
                    (!status.success()).then(|| format!("Terminal child: {status}"))
                }
                Err(e) => Some(e.to_string()),
            };
            exited.push((id, error));
        }
        if !exited.is_empty() {
            for (id, error) in exited {
                if view.workspace.panes.len() == 1 {
                    self.error = error.map(Into::into);
                    event_loop.exit();
                    return;
                }
                if let Some(e) = error {
                    eprintln!("{e}");
                }
                view.workspace.close(id);
            }
            view.arrange(false);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.view else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                view.size = size;
                view.arrange(false);
            }
            WindowEvent::ModifiersChanged(mods) => view.modifiers = mods.state(),
            WindowEvent::Focused(false) => {
                view.modifiers = ModifiersState::empty();
                view.workspace.focused().selection.mouse(false);
                if view.menu.close() {
                    view.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                view.pointer = position;
                let pane = view.workspace.focused();
                if pane.selection.dragging {
                    pane.motion(position, view.theme);
                }
                if view.menu.motion(position) || pane.selection.dragging {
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
                if state == ElementState::Pressed {
                    view.press(event_loop);
                } else {
                    view.workspace.focused().selection.mouse(false);
                }
            }
            WindowEvent::MouseWheel { delta, .. } if !view.menu.is_open() => {
                let Some(id) = view.workspace.hit(view.pointer) else {
                    return;
                };
                let pane = view.workspace.panes.get_mut(&id).unwrap();
                if pane.terminal.alternate() {
                    return;
                }
                pane.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y) * 3.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y / view.theme.height as f64,
                };
                let distance = pane.wheel.trunc() as isize;
                if distance != 0 {
                    pane.wheel -= distance as f64;
                    pane.selection.clear();
                    pane.terminal.scroll_view(distance);
                    view.window.request_redraw();
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => view.send(text.into_bytes()),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed => {
                view.key(&event, event_loop);
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) =
                    view.renderer
                        .render(&view.workspace, view.size, view.blink, &view.menu)
                {
                    eprintln!("Could not present terminal frame: {e}");
                }
            }
            _ => {}
        }
    }
}
