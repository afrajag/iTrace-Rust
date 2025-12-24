use crate::core::RenderObject;
use crate::core::ray::Ray;

/// Maps 3D scene points to rays through the image plane.
pub trait CameraLens: RenderObject + Send + Sync {
    /// Generates a ray passing through (x, y) on the image plane.
    fn get_ray(
        &self,
        x: f32,
        y: f32,
        image_width: i32,
        image_height: i32,
        lens_x: f64,
        lens_y: f64,
        time: f64,
    ) -> Option<Ray>;
}
