use super::Filter;

/// Mitchell-Netravali filter placeholder.
pub struct MitchellFilter { size: f32 }

impl Default for MitchellFilter {
    fn default() -> Self { Self { size: 2.0 } }
}

impl Filter for MitchellFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, _x: f32, _y: f32) -> f32 { 1.0 }
}
