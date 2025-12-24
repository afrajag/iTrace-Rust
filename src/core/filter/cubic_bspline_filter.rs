use super::Filter;

/// Cubic B-spline filter placeholder.
pub struct CubicBSplineFilter { size: f32 }

impl Default for CubicBSplineFilter {
    fn default() -> Self { Self { size: 2.0 } }
}

impl Filter for CubicBSplineFilter {
    fn get_size(&self) -> f32 { self.size }
    fn get(&self, _x: f32, _y: f32) -> f32 { 1.0 }
}
