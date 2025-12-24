/// Multi-pixel reconstruction filter kernel.
pub trait Filter: Send + Sync {
    /// Width in pixels of the filter extents.
    fn get_size(&self) -> f32;

    /// Filter value at offset (x, y).
    fn get(&self, x: f32, y: f32) -> f32;
}

mod box_filter;
mod triangle_filter;
mod gaussian_filter;
mod mitchell_filter;
mod lanczos_filter;
mod sinc_filter;
mod catmull_rom_filter;
mod blackman_harris_filter;
mod cubic_bspline_filter;

pub use box_filter::BoxFilter;
pub use triangle_filter::TriangleFilter;
pub use gaussian_filter::GaussianFilter;
pub use mitchell_filter::MitchellFilter;
pub use lanczos_filter::LanczosFilter;
pub use sinc_filter::SincFilter;
pub use catmull_rom_filter::CatmullRomFilter;
pub use blackman_harris_filter::BlackmanHarrisFilter;
pub use cubic_bspline_filter::CubicBSplineFilter;
