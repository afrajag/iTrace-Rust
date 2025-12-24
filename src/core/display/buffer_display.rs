use crate::core::Display;
use crate::image::{Bitmap, Color};

/// Simple display that writes into an in-memory bitmap.
#[derive(Debug, Clone)]
pub struct BufferDisplay {
    bitmap: Bitmap,
}

impl BufferDisplay {
    pub fn new(width: usize, height: usize) -> Self {
        Self { bitmap: Bitmap::new(width, height, Color::BLACK) }
    }

    pub fn into_bitmap(self) -> Bitmap { self.bitmap }
}

impl Display for BufferDisplay {
    fn image_begin(&mut self, width: i32, height: i32, _bucket_size: i32) {
        if self.bitmap.width() != width as usize || self.bitmap.height() != height as usize {
            self.bitmap = Bitmap::new(width as usize, height as usize, Color::BLACK);
        }
    }

    fn image_prepare(&mut self, _x: i32, _y: i32, _width: i32, _height: i32, _id: i32) {}

    fn image_update(&mut self, x: i32, y: i32, width: i32, height: i32, data: &[Color], _alpha: &[f32]) {
        for j in 0..height {
            for i in 0..width {
                let src_idx = (j * width + i) as usize;
                let dst_x = (x + i) as usize;
                let dst_y = (y + j) as usize;
                self.bitmap.set_pixel(dst_x, dst_y, data[src_idx]);
            }
        }
    }

    fn image_fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color, _alpha: f32) {
        for j in 0..height {
            for i in 0..width {
                let dst_x = (x + i) as usize;
                let dst_y = (y + j) as usize;
                self.bitmap.set_pixel(dst_x, dst_y, color);
            }
        }
    }

    fn image_end(&mut self) {}
}
