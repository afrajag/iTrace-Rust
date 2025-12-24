use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Visualizes each instance with a unique color derived from its identity hash.
#[derive(Default)]
pub struct IDShader;

impl RenderObject for IDShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for IDShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let f = if let (Some(n), Some(ray)) = (state.normal(), state.ray()) {
            ray.dot_vec(n).abs()
        } else {
            1.0
        };

        let hash_rgb = state.instance().map(|_inst| {
            let mut hasher = DefaultHasher::new();
            let addr = state.instance_ptr() as usize;
            addr.hash(&mut hasher);
            (hasher.finish() & 0x00FF_FFFF) as i32
        }).unwrap_or(0x00FF_FF00);

        let mut c = Color::from_rgb_packed(hash_rgb);
        c.scale(f);
        c
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
