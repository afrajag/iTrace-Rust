use crate::core::{CameraLens, RenderObject};
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::math::{Point3, Vector3};
use crate::ITraceAPI;

/// Thin lens camera lens with depth of field.
pub struct ThinLens {
    fov: f32,
    aspect: f32,
    shift_x: f32,
    shift_y: f32,
    focus_distance: f32,
    lens_radius: f32,
    lens_sides: i32,
    lens_rotation: f32,
    lens_rotation_radians: f32,
    au: f32,
    av: f32,
}

impl Default for ThinLens {
    fn default() -> Self {
        Self {
            fov: 90.0,
            aspect: 1.0,
            shift_x: 0.0,
            shift_y: 0.0,
            focus_distance: 1.0,
            lens_radius: 0.0,
            lens_sides: 0,
            lens_rotation: 0.0,
            lens_rotation_radians: 0.0,
            au: 0.0,
            av: 0.0,
        }
    }
}

impl RenderObject for ThinLens {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.fov = pl.get_float("fov", self.fov);
        self.aspect = pl.get_float("aspect", self.aspect.max(1e-6)).max(1e-6);
        self.shift_x = pl.get_float("shift.x", self.shift_x);
        self.shift_y = pl.get_float("shift.y", self.shift_y);

        let focus_default = self.focus_distance.max(1e-4);
        let focus = pl.get_float("focus.distance", focus_default);
        let focus_short = pl.get_float("fdist", focus);
        self.focus_distance = pl.get_float("focus", focus_short).max(1e-4);

        let lens_r_default = self.lens_radius.max(0.0);
        let lens_r = pl.get_float("lens.radius", lens_r_default);
        let lens_r_short = pl.get_float("lensr", lens_r);
        self.lens_radius = pl.get_float("aperture", lens_r_short).max(0.0);

        self.lens_sides = pl.get_int("lens.sides", self.lens_sides);
        self.lens_rotation = pl.get_float("lens.rotation", self.lens_rotation);
        self.update_cache();
        true
    }
}

impl CameraLens for ThinLens {
    fn get_ray(&self, x: f32, y: f32, image_width: i32, image_height: i32, lens_x: f64, lens_y: f64, _time: f64) -> Option<Ray> {
        let denom_w = (image_width - 1).max(1) as f32;
        let denom_h = (image_height - 1).max(1) as f32;
        let du = self.shift_x * self.focus_distance - self.au + (2.0 * self.au * x) / denom_w;
        let dv = self.shift_y * self.focus_distance - self.av + (2.0 * self.av * y) / denom_h;

        let (eye_x, eye_y) = if self.lens_sides < 3 {
            // Match Java ThinLens.getRay():
            // - Concentric map sampling is performed in double precision
            // - cos/sin are computed in double precision
            // - final eyeX/eyeY are cast to float
            let r1 = 2.0 * lens_x - 1.0;
            let r2 = 2.0 * lens_y - 1.0;
            let (r, angle) = if r1 > -r2 {
                if r1 > r2 {
                    (r1, 0.25 * std::f64::consts::PI * r2 / r1)
                } else {
                    (r2, 0.25 * std::f64::consts::PI * (2.0 - r1 / r2))
                }
            } else if r1 < r2 {
                (-r1, 0.25 * std::f64::consts::PI * (4.0 + r2 / r1))
            } else if r2 != 0.0 {
                (-r2, 0.25 * std::f64::consts::PI * (6.0 - r1 / r2))
            } else {
                (-r2, 0.0)
            };
            let r = r * self.lens_radius as f64;
            ((angle.cos() * r) as f32, (angle.sin() * r) as f32)
        } else {
            // Match Java N-gon sampling:
            // - lensY is scaled in double, truncated to int for side
            // - offs is computed using float-cast lensY, then subtract side (float)
            // - a0/a1 are computed in double then cast to float before calling cos/sin
            // - cos/sin run in double, then cast to float; radius scaling is done in float
            let lens_y_scaled = lens_y * self.lens_sides as f64;
            let lens_y_scaled_f = lens_y_scaled as f32;
            let side = (lens_y_scaled as i32) as f32;
            let offs = lens_y_scaled_f - side;
            let dist = lens_x.sqrt() as f32;

            let a0f = (side as f64 * std::f64::consts::PI * 2.0 / self.lens_sides as f64 + self.lens_rotation_radians as f64) as f32;
            let a1f = (((side + 1.0) as f64) * std::f64::consts::PI * 2.0 / self.lens_sides as f64 + self.lens_rotation_radians as f64) as f32;
            let a0 = a0f as f64;
            let a1 = a1f as f64;
            let offs64 = offs as f64;
            let dist64 = dist as f64;

            let ex = ((a0.cos() * (1.0 - offs64) + a1.cos() * offs64) * dist64) as f32 * self.lens_radius;
            let ey = ((a0.sin() * (1.0 - offs64) + a1.sin() * offs64) * dist64) as f32 * self.lens_radius;
            (ex, ey)
        };

        let eye_z = 0.0;
        let dir_x = du;
        let dir_y = dv;
        let dir_z = -self.focus_distance;
        let dir = Vector3::new(dir_x - eye_x, dir_y - eye_y, dir_z - eye_z);
        Some(Ray::from_point_dir(&Point3::new(eye_x, eye_y, eye_z), &dir))
    }
}

impl ThinLens {
    fn update_cache(&mut self) {
        // Keep cache math in f32.
        // Note: Java uses double trig internally, but matching the Java *image* oracle
        // currently requires preserving the previous f32 behavior here.
        self.au = (self.fov * 0.5).to_radians().tan() * self.focus_distance;
        self.av = self.au / self.aspect.max(1e-6);
        self.lens_rotation_radians = self.lens_rotation.to_radians();
    }
}
