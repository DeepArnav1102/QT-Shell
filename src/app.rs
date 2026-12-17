use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use winit::{
    application::ApplicationHandler,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    window::{Window, WindowId},
};

use crate::{
    renderer::Renderer,
    terminal::{Cursor, Screen},
    window::create_window,
};

#[derive(Default)]
pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    screen: Option<Screen>,
    cursor: Option<Cursor>,
    next_cursor_blink: Option<Instant>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Arc::new(create_window(event_loop));
        let mut renderer = Renderer::new(window.clone());
        let size = window.inner_size();
        renderer.resize(size.width, size.height);

        let screen = Screen::new(80, 24);
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.screen = Some(screen);
        self.cursor = Some(Cursor::new());
        self.next_cursor_blink = Some(Instant::now() + Duration::from_millis(500));

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        const CURSOR_BLINK_INTERVAL: Duration = Duration::from_millis(500);

        let Some(next_blink) = self.next_cursor_blink else {
            return;
        };

        let now = Instant::now();
        if now >= next_blink {
            if let Some(cursor) = &mut self.cursor {
                cursor.visible = !cursor.visible;
            }

            self.next_cursor_blink = Some(now + CURSOR_BLINK_INTERVAL);

            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }

        event_loop.set_control_flow(ControlFlow::WaitUntil(
            self.next_cursor_blink.unwrap_or(next_blink),
        ));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }

                if event.logical_key
                    == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Backspace)
                {
                    if let (Some(screen), Some(cursor)) = (&mut self.screen, &mut self.cursor) {
                        if cursor.column > 0 {
                            cursor.column -= 1;
                            screen.set(cursor.row, cursor.column, ' ');
                        }

                        cursor.visible = true;
                        self.next_cursor_blink = Some(Instant::now() + Duration::from_millis(500));

                        if let Some(window) = &self.window {
                            window.request_redraw();
                        }
                    }
                } else if event.logical_key
                    == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter)
                {
                    if let (Some(screen), Some(cursor)) = (&self.screen, &mut self.cursor) {
                        if cursor.row < screen.height().saturating_sub(1) {
                            cursor.row += 1;
                            cursor.column = 0;
                        }
                        cursor.visible = true;
                        self.next_cursor_blink = Some(Instant::now() + Duration::from_millis(500));

                        if let Some(window) = &self.window {
                            window.request_redraw();
                        }
                    }
                } else if event.logical_key
                    == winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowLeft)
                {
                    if let Some(cursor) = &mut self.cursor {
                        if cursor.column > 0 {
                            cursor.column -= 1;
                            cursor.visible = true;
                            self.next_cursor_blink =
                                Some(Instant::now() + Duration::from_millis(500));

                            if let Some(window) = &self.window {
                                window.request_redraw();
                            }
                        }
                    }
                } else if event.logical_key
                    == winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowRight)
                {
                    if let (Some(screen), Some(cursor)) = (&self.screen, &mut self.cursor) {
                        if cursor.column < screen.width().saturating_sub(1) {
                            cursor.column += 1;
                            cursor.visible = true;
                            self.next_cursor_blink =
                                Some(Instant::now() + Duration::from_millis(500));

                            if let Some(window) = &self.window {
                                window.request_redraw();
                            }
                        }
                    }
                } else if let Some(text) = event.text {
                    if let Some(character) = text.chars().next() {
                        if let (Some(screen), Some(cursor)) = (&mut self.screen, &mut self.cursor) {
                            if cursor.row < screen.height() && cursor.column < screen.width() {
                                screen.set(cursor.row, cursor.column, character);
                                if cursor.column < screen.width().saturating_sub(1) {
                                    cursor.column += 1;
                                }
                            }
                            cursor.visible = true;
                            self.next_cursor_blink =
                                Some(Instant::now() + Duration::from_millis(500));

                            if let Some(window) = &self.window {
                                window.request_redraw();
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let (Some(renderer), Some(screen), Some(cursor)) =
                    (&mut self.renderer, &mut self.screen, &self.cursor)
                {
                    renderer.render(screen, cursor);
                }
            }

            _ => {}
        }
    }
}
