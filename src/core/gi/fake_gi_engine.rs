use crate::core::gi::GIEngine;
use crate::core::parameter::gi::FakeGIParameter;
use crate::core::{Options, Scene, ShadingState};
use crate::image::Color;
use crate::math::Vector3;

/// Lightweight fake global illumination approximation.
pub struct FakeGIEngine {
    up: Vector3,
    sky: Color,
    ground: Color,
}

impl Default for FakeGIEngine {
    fn default() -> Self {
        Self {
            up: Vector3::new(0.0, 1.0, 0.0),
            sky: Color::WHITE,
            ground: Color::BLACK,
        }
    }
}

impl GIEngine for FakeGIEngine {
    fn get_irradiance(&self, state: &ShadingState, _diffuse_reflectance: &Color) -> Color {
        let Some(n) = state.normal() else { return Color::BLACK; };
        let cos_theta = Vector3::dot(&self.up, n);
        let sin2 = 1.0 - cos_theta * cos_theta;
        let sine = if sin2 > 0.0 { sin2.sqrt() * 0.5 } else { 0.0 };
        let mut blended = Color::BLACK;
        if cos_theta > 0.0 {
            Color::blend(&self.sky, &self.ground, sine, &mut blended);
        } else {
            Color::blend(&self.ground, &self.sky, sine, &mut blended);
        }
        blended
    }

    fn get_global_radiance(&self, _state: &ShadingState) -> Color {
        Color::BLACK
    }

    fn init(&mut self, options: &mut Options, _scene: &Scene) -> bool {
        self.up = options.get_vector(FakeGIParameter::PARAM_UP, self.up);
        self.up.normalize();
        self.sky = options.get_color(FakeGIParameter::PARAM_SKY, self.sky);
        self.ground = options.get_color(FakeGIParameter::PARAM_GROUND, self.ground);
        self.sky.scale(std::f32::consts::PI);
        self.ground.scale(std::f32::consts::PI);
        true
    }
}
