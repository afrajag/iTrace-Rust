use super::Filter;

/// Gaussian reconstruction filter.
///
/// - size = 3.0
/// - es2 = -exp(-size^2)
/// - weight(x,y) = (exp(-x^2) + es2) * (exp(-y^2) + es2)
pub struct GaussianFilter {
    size: f32,
    es2: f32,
}

impl Default for GaussianFilter {
    fn default() -> Self {
        let size: f32 = 3.0;
        let es2 = -(-size * size).exp();
        Self { size, es2 }
    }
}

impl Filter for GaussianFilter {
    fn get_size(&self) -> f32 { self.size }

    fn get(&self, x: f32, y: f32) -> f32 {
        let gx = (-x * x).exp() + self.es2;
        let gy = (-y * y).exp() + self.es2;
        gx * gy
    }
}
