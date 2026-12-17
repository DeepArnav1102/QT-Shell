use crate::{renderer::Renderer, window::create_window};
use rust_terminal::terminal::Terminal;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

const BLINK: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct App(Option<View>);

struct View {
    window: Arc<Window>,
    renderer: Renderer,
    terminal: Terminal,
    dirty: bool,
    blink: bool,
    next_blink: Instant,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.0.is_some() {
            return;
        }
        let window = Arc::new(create_window(event_loop));
        let mut renderer = Renderer::new(window.clone());
        let size = window.inner_size();
        renderer.resize(size.width, size.height);
        window.request_redraw();
        self.0 = Some(View {
            window,
            renderer,
            terminal: Terminal::new(80, 24),
            dirty: true,
            blink: true,
            next_blink: Instant::now() + BLINK,
        });
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = &mut self.0 else { return };
        let now = Instant::now();
        if now >= view.next_blink {
            view.blink = !view.blink;
            view.next_blink = now + BLINK;
            view.window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(view.next_blink));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.0 else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                view.renderer.resize(size.width, size.height);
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
                view.dirty = true;
                view.blink = true;
                view.next_blink = Instant::now() + BLINK;
                view.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                view.renderer.render(&view.terminal, view.dirty, view.blink);
                view.dirty = false;
            }
            _ => {}
        }
    }
}
