use super::Filter;

/// Blackman-Harris filter placeholder.
pub struct BlackmanHarrisFilter { size: f32 }

impl Default for BlackmanHarrisFilter {
    fn default() -> Self { Self { size: 2.0 } }
}

impl Filter for BlackmanHarrisFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, _x: f32, _y: f32) -> f32 { 1.0 }
}
