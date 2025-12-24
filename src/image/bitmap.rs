use crate::image::Color;

/// Simple floating-point bitmap used for image IO and intermediate buffers.
#[derive(Clone, Debug)]
pub struct Bitmap {
    width: usize,
    height: usize,
    data: Vec<Color>,
}

impl Bitmap {
    pub fn new(width: usize, height: usize, fill: Color) -> Self {
        let data = vec![fill; width * height];
        Self { width, height, data }
    }

    pub fn width(&self) -> usize { self.width }
    pub fn height(&self) -> usize { self.height }

    pub fn get_pixel(&self, x: usize, y: usize) -> Color {
        self.data[y * self.width + x]
    }

    pub fn set_pixel(&mut self, x: usize, y: usize, c: Color) {
        self.data[y * self.width + x] = c;
    }

    pub fn data(&self) -> &[Color] { &self.data }
    pub fn data_mut(&mut self) -> &mut [Color] { &mut self.data }
}
