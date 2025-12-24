use super::Filter;

/// Lanczos filter placeholder.
pub struct LanczosFilter { size: f32 }

impl Default for LanczosFilter {
    fn default() -> Self { Self { size: 3.0 } }
}

impl Filter for LanczosFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, _x: f32, _y: f32) -> f32 { 1.0 }
}
