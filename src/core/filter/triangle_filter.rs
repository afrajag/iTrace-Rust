use super::Filter;

/// Triangle reconstruction filter.
///
/// - size = 2.0
/// - weight(x,y) = (1 - |x|) * (1 - |y|)
pub struct TriangleFilter { size: f32 }

impl Default for TriangleFilter {
    fn default() -> Self { Self { size: 2.0 } }
}

impl Filter for TriangleFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, x: f32, y: f32) -> f32 {
        (1.0 - x.abs()) * (1.0 - y.abs())
    }
}
