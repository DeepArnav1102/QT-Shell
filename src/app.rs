use std::sync::Arc;
    
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
    };

use crate::{
    window::create_window,
    renderer::Renderer,
};

pub struct App{
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
}

impl Default for App{
    fn default() -> Self{
        Self{
            window:None,
            renderer:None,
        }
    }
}
        


impl ApplicationHandler for App{
    fn resumed(&mut self, event_loop: &ActiveEventLoop){
        let window = Arc::new(create_window(event_loop));
        let renderer = Renderer::new(window.clone());

        self.window = Some(window);
        self.renderer = Some(renderer);
    }

    fn window_event(&mut self, 
                    event_loop: &ActiveEventLoop,
                    _id: WindowId,
                    event:WindowEvent,
                    ){
        match event{
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer{
                    renderer.resize(size.width, size.height);
                }
                if let Some(window) = &self.window{
                    window.request_redraw();
                }
            }

            WindowEvent::RedrawRequested => {
                if let Some(renderer) = &mut self.renderer{
                    renderer.render();
                }
            }

            _ => {}
        }
    }
}
            
