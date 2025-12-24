use crate::core::gi::GIEngine;
use crate::core::parameter::gi::AmbientOcclusionGIParameter;
use crate::core::{Options, Ray, Scene, ShadingState};
use crate::image::Color;
use crate::math::Vector3;

/// Ambient occlusion GI engine.
pub struct AmbientOcclusionGIEngine {
    bright: Color,
    dark: Color,
    samples: i32,
    max_dist: f32,
}

impl Default for AmbientOcclusionGIEngine {
    fn default() -> Self {
        Self {
            bright: Color::WHITE,
            dark: Color::BLACK,
            samples: 32,
            max_dist: f32::INFINITY,
        }
    }
}

impl GIEngine for AmbientOcclusionGIEngine {
    fn get_global_radiance(&self, _state: &ShadingState) -> Color {
        Color::BLACK
    }

    fn init(&mut self, options: &mut Options, _scene: &Scene) -> bool {
        self.bright = options.get_color(AmbientOcclusionGIParameter::PARAM_BRIGHT, self.bright);
        self.dark = options.get_color(AmbientOcclusionGIParameter::PARAM_DARK, self.dark);
        self.samples = options.get_int(AmbientOcclusionGIParameter::PARAM_SAMPLES, self.samples);
        self.max_dist = options.get_float(AmbientOcclusionGIParameter::PARAM_MAXDIST, self.max_dist);
        if self.max_dist <= 0.0 {
            self.max_dist = f32::INFINITY;
        }
        true
    }

    fn get_irradiance(&self, state: &ShadingState, _diffuse_reflectance: &Color) -> Color {
        let (Some(onb), Some(p)) = (state.basis(), state.point()) else { return Color::BLACK; };
        let mut w = Vector3::default();
        let mut result = Color::BLACK;
        let samples = self.samples.max(0);
        for i in 0..samples {
            let xi = state.get_random(i, 0, samples) as f32;
            let xj = state.get_random(i, 1, samples) as f32;
            let phi = (2.0 * std::f32::consts::PI) * xi;
            let cos_phi = phi.cos();
            let sin_phi = phi.sin();
            let sin_theta = xj.sqrt();
            let cos_theta = (1.0 - xj).sqrt();
            w.x = cos_phi * sin_theta;
            w.y = sin_phi * sin_theta;
            w.z = cos_theta;
            let w_world = onb.transform(&w);
            let mut r = Ray::from_point_dir(p, &w_world);
            r.set_max(self.max_dist);
            let mask = state.trace_shadow(&r);
            let mut blended = Color::BLACK;
            Color::blend_mask(&self.bright, &self.dark, &mask, &mut blended);
            result.add(&blended);
        }
        result.scale(std::f32::consts::PI / samples.max(1) as f32);
        result
    }
}
