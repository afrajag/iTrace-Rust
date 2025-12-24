use crate::core::parameter::light::{DirectionalLightParameter, LightParameter};
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{LightSource, RenderObject, ShadingState};
use crate::image::Color;
use crate::math::{OrthoNormalBasis, Point3, Vector3};
use crate::ITraceAPI;

/// Directional spotlight emitting parallel rays across a circular footprint.
pub struct DirectionalSpotlight {
    source: Point3,
    direction: Vector3,
    basis: OrthoNormalBasis,
    radius: f32,
    radius2: f32,
    radiance: Color,
}

impl Default for DirectionalSpotlight {
    fn default() -> Self {
        let mut direction = Vector3::new(0.0, 0.0, -1.0);
        direction.normalize();
        let basis = OrthoNormalBasis::make_from_w(&direction);
        Self {
            source: Point3::new(0.0, 0.0, 0.0),
            direction,
            basis,
            radius: 1.0,
            radius2: 1.0,
            radiance: Color::WHITE,
        }
    }
}

impl RenderObject for DirectionalSpotlight {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.source = pl.get_point(DirectionalLightParameter::PARAM_SOURCE, self.source);
        self.direction = pl.get_vector(DirectionalLightParameter::PARAM_DIRECTION, self.direction);
        self.direction.normalize();
        self.radius = pl.get_float(DirectionalLightParameter::PARAM_RADIUS, self.radius);
        self.radius2 = self.radius * self.radius;
        self.basis = OrthoNormalBasis::make_from_w(&self.direction);
        self.radiance = pl.get_color(LightParameter::PARAM_RADIANCE, self.radiance);
        true
    }
}

impl LightSource for DirectionalSpotlight {
    fn get_num_samples(&self) -> i32 { 1 }

    fn get_samples(&self, state: &mut ShadingState) {
        let (Some(p), Some(n), Some(ng)) = (state.point(), state.normal(), state.geo_normal()) else { return; };
        if Vector3::dot(&self.direction, ng) >= 0.0 || Vector3::dot(&self.direction, n) >= 0.0 {
            return;
        }
        let mut x = p.x - self.source.x;
        let mut y = p.y - self.source.y;
        let mut z = p.z - self.source.z;
        let t = x * self.direction.x + y * self.direction.y + z * self.direction.z;
        if t < 0.0 {
            return;
        }
        x -= t * self.direction.x;
        y -= t * self.direction.y;
        z -= t * self.direction.z;
        if (x * x + y * y + z * z) > self.radius2 {
            return;
        }
        let target = Point3::new(self.source.x + x, self.source.y + y, self.source.z + z);
        let mut sample = crate::core::LightSample::new();
        sample.set_shadow_ray(Ray::from_points(p, &target));
        sample.set_radiance(self.radiance, self.radiance);
        sample.trace_shadow(state);
        state.add_sample(sample);
    }

    fn get_photon(&self, rand_x1: f64, rand_y1: f64, _rand_x2: f64, _rand_y2: f64, p: &mut Point3, dir: &mut Vector3, power: &mut Color) {
        let phi = (2.0 * std::f64::consts::PI * rand_x1) as f32;
        let s = (1.0 - rand_y1 as f32).sqrt();
        dir.x = self.radius * phi.cos() * s;
        dir.y = self.radius * phi.sin() * s;
        dir.z = 0.0;
        *dir = self.basis.transform(dir);
        p.x = self.source.x + dir.x;
        p.y = self.source.y + dir.y;
        p.z = self.source.z + dir.z;
        *dir = self.direction;
        *power = self.radiance;
        power.scale(std::f32::consts::PI * self.radius2);
    }

    fn get_power(&self) -> f32 {
        self.radiance.copy().scale(std::f32::consts::PI * self.radius2).luminance()
    }

    fn create_instance(&self) -> Option<crate::core::Instance> { None }
}
