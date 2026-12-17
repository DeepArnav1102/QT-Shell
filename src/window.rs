use winit::{
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes},
};

use crate::{renderer::menu::MenuBar, theme::Theme};

pub fn create_window(
    event_loop: &ActiveEventLoop,
    theme: Theme,
) -> Result<Window, winit::error::OsError> {
    event_loop.create_window(
        WindowAttributes::default()
            .with_title("Rust Terminal")
            .with_inner_size(theme.pixels(80, 24))
            .with_min_inner_size(MenuBar::minimum_size(theme)),
    )
}
