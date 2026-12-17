use crate::{renderer::Renderer, theme::Theme, window::create_window};
use rust_terminal::terminal::Terminal;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

const BLINK: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct App {
    view: Option<View>,
    pub error: Option<Box<dyn std::error::Error>>,
}

struct View {
    window: Arc<Window>,
    renderer: Renderer,
    terminal: Terminal,
    theme: Theme,
    size: PhysicalSize<u32>,
    blink: bool,
    next_blink: Instant,
}

impl View {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, Box<dyn std::error::Error>> {
        let theme = Theme::load();
        let window = Arc::new(create_window(event_loop, theme)?);
        let renderer = Renderer::new(window.clone(), theme)?;
        let size = window.inner_size();
        let (columns, rows) = theme.grid(size);
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            terminal: Terminal::new(columns, rows),
            theme,
            size,
            blink: true,
            next_blink: Instant::now() + BLINK,
        })
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match View::new(event_loop) {
            Ok(view) => self.view = Some(view),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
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
        event_loop.set_control_flow(ControlFlow::WaitUntil(view.next_blink));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.view else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                view.size = size;
                if size.width == 0 || size.height == 0 {
                    return;
                }
                let (columns, rows) = view.theme.grid(size);
                view.terminal.resize(columns, rows);
                view.window.request_redraw();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let bytes: &[u8] = match event.logical_key {
                    Key::Named(NamedKey::Backspace) => b"\x08 \x08",
                    Key::Named(NamedKey::Enter) => b"\r\n",
                    Key::Named(NamedKey::ArrowLeft) => b"\x1b[D",
                    Key::Named(NamedKey::ArrowRight) => b"\x1b[C",
                    _ => event.text.as_deref().unwrap_or_default().as_bytes(),
                };
                view.terminal.write_output(bytes);
                view.blink = true;
                view.next_blink = Instant::now() + BLINK;
                view.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = view.renderer.render(&view.terminal, view.size, view.blink) {
                    eprintln!("Could not present terminal frame: {e}");
                }
            }
            _ => {}
        }
    }
}
