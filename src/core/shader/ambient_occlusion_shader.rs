use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Simple ambient occlusion shader.
pub struct AmbientOcclusionShader {
    bright: Color,
    dark: Color,
    samples: i32,
    max_dist: f32,
}

impl Default for AmbientOcclusionShader {
    fn default() -> Self {
        Self { bright: Color::WHITE, dark: Color::BLACK, samples: 32, max_dist: f32::INFINITY }
    }
}

impl RenderObject for AmbientOcclusionShader {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.bright = pl.get_color("bright", self.bright);
        self.dark = pl.get_color("dark", self.dark);
        self.samples = pl.get_int("samples", self.samples);
        self.max_dist = pl.get_float("maxdist", self.max_dist);
        if self.max_dist <= 0.0 {
            self.max_dist = f32::INFINITY;
        }
        true
    }
}

impl Shader for AmbientOcclusionShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        state.occlusion(self.samples, self.max_dist, self.bright, self.dark)
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
