use super::Filter;

/// Catmull-Rom filter placeholder.
pub struct CatmullRomFilter { size: f32 }

impl Default for CatmullRomFilter {
    fn default() -> Self { Self { size: 2.0 } }
}

impl Filter for CatmullRomFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, _x: f32, _y: f32) -> f32 { 1.0 }
}
