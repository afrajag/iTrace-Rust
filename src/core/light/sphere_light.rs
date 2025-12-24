use crate::core::LightSource;
use crate::core::parameter::light::{LightParameter, SphereLightParameter};
use crate::core::ray::Ray;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::parameter_list::ParameterList;
use crate::core::Instance;
use crate::image::Color;
use crate::math::{OrthoNormalBasis, Point3, Solvers, Vector3};
use crate::ITraceAPI;

/// Spherical area light that also acts as a shader for its own geometry.
pub struct SphereLight {
    radiance: Color,
    num_samples: i32,
    center: Point3,
    radius: f32,
    r2: f32,
}

impl Default for SphereLight {
    fn default() -> Self {
        Self {
            radiance: Color::WHITE,
            num_samples: 4,
            center: Point3::new(0.0, 0.0, 0.0),
            radius: 1.0,
            r2: 1.0,
        }
    }
}

impl RenderObject for SphereLight {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        // Commonly specifies sphere lights as:
        //   color { ... }
        //   radiance <scalar>
        // while the underlying light expects a full radiance Color.
        // Prefer an explicit `radiance` color if present; otherwise combine `color` with scalar `radiance`.
        let radiance_scalar = pl.get_float(LightParameter::PARAM_RADIANCE, f32::NAN);
        if radiance_scalar.is_nan() {
            self.radiance = pl.get_color(LightParameter::PARAM_RADIANCE, self.radiance);
        } else {
            let mut c = pl.get_color("color", Color::WHITE);
            c.scale(radiance_scalar);
            self.radiance = c;
        }
        self.num_samples = pl.get_int(LightParameter::PARAM_SAMPLES, self.num_samples);
        self.radius = pl.get_float(SphereLightParameter::PARAM_RADIUS, self.radius);
        self.r2 = self.radius * self.radius;
        self.center = pl.get_point(SphereLightParameter::PARAM_CENTER, self.center);
        true
    }
}

impl SphereLight {
    fn is_visible(&self, state: &ShadingState) -> bool {
        if let Some(p) = state.point() {
            return p.distance_to_squared(&self.center) > self.r2;
        }
        false
    }
}

impl LightSource for SphereLight {
    fn get_num_samples(&self) -> i32 { self.num_samples }

    fn get_samples(&self, state: &mut ShadingState) {
        if self.num_samples <= 0 || !self.is_visible(state) {
            return;
        }
        let (Some(p), Some(n), Some(_ng)) = (state.point().cloned(), state.normal().cloned(), state.geo_normal().cloned()) else { return; };
        let mut wc = Vector3::default();
        Point3::sub(&self.center, &p, &mut wc);
        let l2 = wc.length_squared();
        if l2 <= self.r2 {
            return;
        }
        // top point of sphere relative to shading normal
        let top_x = wc.x + n.x * self.radius;
        let top_y = wc.y + n.y * self.radius;
        let top_z = wc.z + n.z * self.radius;
        if n.dot_components(top_x, top_y, top_z) <= 0.0 {
            return;
        }
        let cos_theta_max = (1.0 - self.r2 / Vector3::dot(&wc, &wc)).max(0.0).sqrt();
        let basis = OrthoNormalBasis::make_from_w(&wc);
        let samples = if state.diffuse_depth() > 0 { 1 } else { self.num_samples };
        let scale = 2.0 * std::f32::consts::PI * (1.0 - cos_theta_max);
        let mut c = self.radiance;
        c.scale(scale / samples as f32);
        for i in 0..samples {
            let rand_x = state.get_random(i, 0, samples) as f64;
            let rand_y = state.get_random(i, 1, samples) as f64;
            let cos_theta = (1.0 - rand_x) as f32 * cos_theta_max + rand_x as f32;
            let sin_theta = (1.0 - cos_theta * cos_theta).sqrt();
            let phi = (rand_y * 2.0 * std::f64::consts::PI) as f32;
            let mut dir = Vector3::new(phi.cos() * sin_theta, phi.sin() * sin_theta, cos_theta);
            let dir = basis.transform(&mut dir);
            let cos_n = Vector3::dot(&dir, &n);
            if cos_n <= 0.0 {
                continue;
            }

            let ocx = p.x - self.center.x;
            let ocy = p.y - self.center.y;
            let ocz = p.z - self.center.z;
            let qa = Vector3::dot(&dir, &dir);
            let qb = 2.0 * (dir.x * ocx + dir.y * ocy + dir.z * ocz);
            let qc = (ocx * ocx + ocy * ocy + ocz * ocz) - self.r2;
            if let Some(ts) = Solvers::solve_quadric(qa as f64, qb as f64, qc as f64) {
                let mut sample = crate::core::LightSample::new();
                let mut shadow = Ray::from_point_dir(&p, &dir);
                shadow.set_max(ts[0] as f32);
                sample.set_shadow_ray(shadow);
                sample.set_radiance(c, c);
                sample.trace_shadow(state);
                state.add_sample(sample);
            }
        }
    }

    fn get_photon(&self, rand_x1: f64, rand_y1: f64, rand_x2: f64, rand_y2: f64, p: &mut Point3, dir: &mut Vector3, power: &mut Color) {
        let z = 1.0 - 2.0 * rand_x2 as f32;
        let r = (1.0 - z * z).max(0.0).sqrt();
        let phi = (2.0 * std::f64::consts::PI * rand_y2) as f32;
        let x = r * phi.cos();
        let y = r * phi.sin();
        p.x = self.center.x + x * self.radius;
        p.y = self.center.y + y * self.radius;
        p.z = self.center.z + z * self.radius;

        let basis = OrthoNormalBasis::make_from_w(&Vector3::new(x, y, z));
        let phi = (2.0 * std::f64::consts::PI * rand_x1) as f32;
        let cos_phi = phi.cos();
        let sin_phi = phi.sin();
        let sin_theta = (rand_y1 as f32).sqrt();
        let cos_theta = (1.0 - rand_y1 as f32).sqrt();
        dir.x = cos_phi * sin_theta;
        dir.y = sin_phi * sin_theta;
        dir.z = cos_theta;
        let dir_in = *dir;
        basis.transform_into(&dir_in, dir);
        *power = self.radiance;
        power.scale(std::f32::consts::PI * std::f32::consts::PI * 4.0 * self.r2);
    }

    fn get_power(&self) -> f32 {
        let mut c = self.radiance;
        c.scale(std::f32::consts::PI * std::f32::consts::PI * 4.0 * self.r2);
        c.luminance()
    }

    fn create_instance(&self) -> Option<Instance> { None }
}

impl Shader for SphereLight {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if !state.include_lights() {
            return Color::BLACK;
        }
        state.faceforward();
        if state.is_behind() {
            Color::BLACK
        } else {
            self.radiance
        }
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}