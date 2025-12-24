use crate::core::{RenderObject, ShadingState};
use crate::image::Color;
use crate::math::{Point3, Vector3};

/// Interface for light-emitting primitives.
pub trait LightSource: RenderObject + Send + Sync {
    /// Maximum number of samples used for statistics.
    fn get_num_samples(&self) -> i32;

    /// Sample direct illumination; implementations can add samples to the shading state.
    fn get_samples(&self, state: &mut ShadingState);

    /// Emit a photon from the light source.
    fn get_photon(&self, rand_x1: f64, rand_y1: f64, rand_x2: f64, rand_y2: f64, p: &mut Point3, dir: &mut Vector3, power: &mut Color);

    /// Total emitted power.
    fn get_power(&self) -> f32;

    /// Create an instance representing the geometry of this light; return None for non-area lights.
    fn create_instance(&self) -> Option<crate::core::Instance>;
}
