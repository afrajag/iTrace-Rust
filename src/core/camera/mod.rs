use crate::core::camera_lens::CameraLens;
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::RenderObject;
use crate::math::{Matrix4, MovingMatrix4, Point3};
use crate::system::{Module, UI};
use crate::ITraceAPI;
use std::sync::OnceLock;

const PARAM_SHUTTER_OPEN: &str = "shutter.open";
const PARAM_SHUTTER_CLOSE: &str = "shutter.close";
const PARAM_TRANSFORM: &str = "transform";

/// Camera that mounts a lens and handles motion blur shutter timing.
pub struct Camera {
    lens: Box<dyn CameraLens>,
    shutter_open: f32,
    shutter_close: f32,
    c2w: MovingMatrix4,
    w2c: MovingMatrix4,
}

impl Camera {
    pub fn new(lens: Box<dyn CameraLens>) -> Self {
        Self {
            lens,
            shutter_open: 0.0,
            shutter_close: 0.0,
            c2w: MovingMatrix4::new_static(Matrix4::IDENTITY),
            w2c: MovingMatrix4::new_static(Matrix4::IDENTITY),
        }
    }

    /// Maps a sample in [0,1) to an absolute shutter time using a tent filter warp.
    pub fn get_time(&self, mut time: f32) -> f32 {
        if self.shutter_open >= self.shutter_close {
            return self.shutter_open;
        }
        if time < 0.5 {
            time = -1.0 + (2.0 * time).sqrt();
        } else {
            time = 1.0 - (2.0 - 2.0 * time).sqrt();
        }
        let t = 0.5 * (time + 1.0);
        (1.0 - t) * self.shutter_open + t * self.shutter_close
    }

    /// Generates a ray through the specified pixel in world space.
    pub fn get_ray(
        &self,
        x: f32,
        y: f32,
        image_width: i32,
        image_height: i32,
        lens_x: f64,
        lens_y: f64,
        time: f32,
    ) -> Option<Ray> {
        let lens_ray = self
            .lens
            .get_ray(x, y, image_width, image_height, lens_x, lens_y, time as f64)?;
        let m = self.c2w.sample(time);
        let mut ray = lens_ray.transform(Some(&m));
        ray.normalize();

        // Debug helper: print the first generated ray and camera transform.
        // Enable with: `ITRACE_DUMP_CAMERA_RAY=1`.
        // Important: cache the env var so we don't pay per-ray lookup overhead.
        static ENABLED: OnceLock<bool> = OnceLock::new();
        static DUMPED: OnceLock<()> = OnceLock::new();
        let enabled = *ENABLED.get_or_init(|| {
            std::env::var("ITRACE_DUMP_CAMERA_RAY")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false)
        });
        if enabled {
            DUMPED.get_or_init(|| {
                UI::print_info(
                    Module::CAM,
                    format!(
                        "Camera c2w (t={:.3}): [[{:.3} {:.3} {:.3} | {:.3}] [{:.3} {:.3} {:.3} | {:.3}] [{:.3} {:.3} {:.3} | {:.3}]]",
                        time,
                        m.m00,
                        m.m01,
                        m.m02,
                        m.m03,
                        m.m10,
                        m.m11,
                        m.m12,
                        m.m13,
                        m.m20,
                        m.m21,
                        m.m22,
                        m.m23,
                    ),
                );
                UI::print_info(
                    Module::CAM,
                    format!(
                        "First ray: o=({:.3},{:.3},{:.3}) d=({:.6},{:.6},{:.6})",
                        ray.ox, ray.oy, ray.oz, ray.dx, ray.dy, ray.dz
                    ),
                );
            });
        }
        Some(ray)
    }

    /// Generates a ray from the camera origin toward a world-space point.
    pub fn get_ray_to(&self, p: &Point3, time: f32) -> Ray {
        let origin = if self.c2w.num_segments() == 0 {
            Point3::new(0.0, 0.0, 0.0)
        } else {
            self.c2w.sample(time).transform_p(&Point3::new(0.0, 0.0, 0.0))
        };
        Ray::from_points(&origin, p)
    }

    pub fn camera_to_world(&self, time: f32) -> Matrix4 {
        self.c2w.sample(time)
    }

    pub fn world_to_camera(&self, time: f32) -> Matrix4 {
        self.w2c.sample(time)
    }

    pub fn shutter_open(&self) -> f32 { self.shutter_open }
    pub fn shutter_close(&self) -> f32 { self.shutter_close }
}

impl RenderObject for Camera {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        let _ = api;
        self.shutter_open = pl.get_float(PARAM_SHUTTER_OPEN, self.shutter_open);
        self.shutter_close = pl.get_float(PARAM_SHUTTER_CLOSE, self.shutter_close);
        self.c2w = pl.get_moving_matrix(PARAM_TRANSFORM, self.c2w.clone());
        self.w2c = match self.c2w.inverse() {
            Some(inv) => inv,
            None => {
                UI::print_warning(Module::CAM, "Unable to compute camera's inverse transform".to_string());
                MovingMatrix4::new_static(Matrix4::IDENTITY)
            }
        };
        self.lens.update(pl, api)
    }
}

pub mod pinhole_lens;
pub mod thin_lens;

pub use pinhole_lens::PinholeLens;
pub use thin_lens::ThinLens;
