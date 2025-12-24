use std::sync::Arc;

use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::texture_cache::TextureCache;
use crate::image::Color;
use crate::ITraceAPI;

/// Ambient occlusion shader using a texture to drive the bright color.
pub struct TexturedAmbientOcclusionShader {
    bright: Color,
    dark: Color,
    samples: i32,
    max_dist: f32,
    tex: Option<Arc<crate::core::texture::Texture>>,
}

impl Default for TexturedAmbientOcclusionShader {
    fn default() -> Self {
        Self { bright: Color::WHITE, dark: Color::BLACK, samples: 32, max_dist: f32::INFINITY, tex: None }
    }
}

impl RenderObject for TexturedAmbientOcclusionShader {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        self.bright = pl.get_color("bright", self.bright);
        self.dark = pl.get_color("dark", self.dark);
        self.samples = pl.get_int("samples", self.samples);
        self.max_dist = pl.get_float("maxdist", self.max_dist);
        if self.max_dist <= 0.0 { self.max_dist = f32::INFINITY; }
        if let Some(filename) = pl.get_optional_string("texture") {
            let path = api.resolve_texture_path(&filename);
            self.tex = Some(TextureCache::get_texture(&path, false));
        }
        self.tex.is_some()
    }
}

impl Shader for TexturedAmbientOcclusionShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let bright = if let (Some(tex), Some(uv)) = (self.tex.as_ref(), state.uv().copied()) {
            tex.get_pixel(uv.x, uv.y)
        } else {
            self.bright
        };
        state.occlusion(self.samples, self.max_dist, bright, self.dark)
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
