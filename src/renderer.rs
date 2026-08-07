use std::{num::NonZeroU32, sync::Arc};
use softbuffer::{Context, Surface};
use winit::window::Window;

use crate::text::TextRenderer;

pub struct Renderer{
    surface: Surface<Arc<Window> , Arc<Window>>,
    pub text: TextRenderer,
    width: u32,
    height: u32,
}

impl Renderer{
    pub fn new(window: Arc<Window>) -> Self{
        let context = Context::new(window.clone()).unwrap();
        let surface = Surface::new(&context, window).unwrap();

        Self{ surface,
              width: 0,
              height: 0,
              text: TextRenderer::new(),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32){
        if width == 0 || height == 0{
            return;
        }

        self.width = width;
        self.height = height;

        self.surface.resize(NonZeroU32::new(width).unwrap(),
                            NonZeroU32::new(height).unwrap(),
                            ).unwrap();

        self.text.resize(width as f32, height as f32);
    }

    pub fn render(&mut self){
        let mut frame = self.surface.buffer_mut().unwrap();

        frame.fill(0x000000);

        self.text.set_text("Hello, World!");

        self.text.draw( &mut frame,
                        self.width,
                        self.height,
                        );

        frame.present().unwrap();
    }
}










