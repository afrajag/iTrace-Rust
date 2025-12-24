use crate::core::parameter::light::PointLightParameter;
use crate::core::ray::Ray;
use crate::core::{LightSource, RenderObject, ShadingState};
use crate::core::parameter_list::ParameterList;
use crate::image::Color;
use crate::math::{Point3, Vector3};
use crate::core::LightSample;
use crate::ITraceAPI;

/// Simple point light emitting equally in all directions.
pub struct PointLight {
    light_point: Point3,
    power: Color,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            light_point: Point3::new(0.0, 0.0, 0.0),
            power: Color::WHITE,
        }
    }
}

impl RenderObject for PointLight {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.light_point = pl.get_point(PointLightParameter::PARAM_CENTER, self.light_point);
        self.power = pl.get_color(PointLightParameter::PARAM_POWER, self.power);
        true
    }
}

impl LightSource for PointLight {
    fn get_num_samples(&self) -> i32 { 1 }

    fn get_samples(&self, state: &mut ShadingState) {
        let (Some(p), Some(n), Some(ng)) = (state.point(), state.normal(), state.geo_normal()) else { return; };
        let mut d = Vector3::default();
        Point3::sub(&self.light_point, p, &mut d);
        if Vector3::dot(&d, n) > 0.0 && Vector3::dot(&d, ng) > 0.0 {
            let mut sample = LightSample::new();
            sample.set_shadow_ray(Ray::from_points(p, &self.light_point));
            let mut ldiff = self.power;
            let mut lspec = self.power;
            let scale = 1.0 / (4.0 * std::f32::consts::PI * self.light_point.distance_to_squared(p));
            ldiff.scale(scale);
            lspec.scale(scale);
            sample.set_radiance(ldiff, lspec);
            sample.trace_shadow(state);
            state.add_sample(sample);
        }
    }

    fn get_photon(&self, x1: f64, y1: f64, _x2: f64, _y2: f64, p: &mut Point3, dir: &mut Vector3, power: &mut Color) {
        *p = self.light_point;
        let phi = (2.0 * std::f64::consts::PI * x1) as f32;
        let s = (y1 * (1.0 - y1)).sqrt() as f32;
        dir.x = phi.cos() * s;
        dir.y = phi.sin() * s;
        dir.z = 1.0 - 2.0 * y1 as f32;
        *power = self.power;
    }

    fn get_power(&self) -> f32 { self.power.luminance() }

    fn create_instance(&self) -> Option<crate::core::Instance> { None }
}
