use super::Filter;

/// Sinc filter placeholder.
pub struct SincFilter { size: f32 }

impl Default for SincFilter {
    fn default() -> Self { Self { size: 3.0 } }
}

impl Filter for SincFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, _x: f32, _y: f32) -> f32 { 1.0 }
}
