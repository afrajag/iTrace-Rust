use super::Filter;

/// Box filter placeholder.
pub struct BoxFilter { size: f32 }

impl Default for BoxFilter {
    fn default() -> Self { Self { size: 1.0 } }
}

impl Filter for BoxFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, _x: f32, _y: f32) -> f32 { 1.0 }
}
