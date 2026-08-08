use winit::{
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes},
};

pub fn create_window(event_loop: &ActiveEventLoop) -> Window {
    event_loop
        .create_window(WindowAttributes::default().with_title("Rust Terminal"))
        .unwrap()
}
