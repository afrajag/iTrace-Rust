#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct XyzColor {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl XyzColor {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn mul(&mut self, s: f32) -> &mut Self {
        self.x *= s;
        self.y *= s;
        self.z *= s;
        self
    }

    pub fn normalize(&mut self) {
        let sum = self.x + self.y + self.z;
        if sum < 1e-6 {
            return;
        }
        let inv = 1.0 / sum;
        self.x *= inv;
        self.y *= inv;
        self.z *= inv;
    }
}
