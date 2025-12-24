use crate::core::{CameraLens, RenderObject};
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::math::{Point3, Vector3};
use crate::ITraceAPI;

/// Simple pinhole camera lens.
pub struct PinholeLens {
    fov: f32,
    aspect: f32,
    shift_x: f32,
    shift_y: f32,
}

impl Default for PinholeLens {
    fn default() -> Self {
        // Match Java defaults (PinholeLens.java)
        Self {
            fov: 90.0,
            aspect: 1.0,
            shift_x: 0.0,
            shift_y: 0.0,
        }
    }
}

impl RenderObject for PinholeLens {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.fov = pl.get_float("fov", self.fov);
        self.aspect = pl.get_float("aspect", self.aspect);
        self.shift_x = pl.get_float("shift.x", self.shift_x);
        self.shift_y = pl.get_float("shift.y", self.shift_y);
        true
    }
}

impl CameraLens for PinholeLens {
    fn get_ray(&self, x: f32, y: f32, image_width: i32, image_height: i32, _lens_x: f64, _lens_y: f64, _time: f64) -> Option<Ray> {
        // au = tan(radians(fov * 0.5)); av = au / aspect
        // du = shiftX - au + (2*au*x)/(w-1)
        // dv = shiftY - av + (2*av*y)/(h-1)
        let w = image_width.max(1) as f32;
        let h = image_height.max(1) as f32;
        let denom_w = (w - 1.0).max(1.0);
        let denom_h = (h - 1.0).max(1.0);

        // Java computes this in double precision:
        //   au = (float) Math.tan(Math.toRadians(fov * 0.5f));
        // Use f64 intermediates and cast to f32 to match more closely.
        let au = (((self.fov as f64) * 0.5).to_radians().tan()) as f32;
        let av = au / self.aspect;

        let du = self.shift_x - au + (2.0 * au * x) / denom_w;
        let dv = self.shift_y - av + (2.0 * av * y) / denom_h;

        Some(Ray::from_point_dir(&Point3::new(0.0, 0.0, 0.0), &Vector3::new(du, dv, -1.0)))
    }
}
