use cosmic_text::{
    Attrs, Buffer, FontSystem, Metrics, Shaping, SwashCache,
};

pub struct TextRenderer{
    font_system: FontSystem,
    swash_cache: SwashCache,
    buffer: Buffer,
}

impl TextRenderer {
    pub fn new() -> Self{
        let mut font_system = FontSystem::new();
        let metrics = Metrics::new(20.0,28.0);
        let buffer = Buffer::new(&mut font_system, metrics);

        Self{
            font_system,
            swash_cache: SwashCache::new(),
            buffer,
        }
    }

    pub fn resize(&mut self, width: f32, height: f32){
        let mut buffer = self.buffer.borrow_with(&mut self.font_system);
        buffer.set_size(Some(width),Some(height));
    }

    pub fn set_text(&mut self, text: &str){
        
        let mut buffer = self.buffer.borrow_with(&mut self.font_system);
    
        buffer.set_text(
            text,
            &Attrs::new(),
            Shaping::Advanced,
            None,
            );
    }

    pub fn draw(
        &mut self,
        _framebuffer: &mut [u32],
        _width: u32,
        _height: u32,
        ){


        }
}







