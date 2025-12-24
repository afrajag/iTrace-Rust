use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Visualizes interpolated UV coordinates.
#[derive(Default)]
pub struct UVShader;

impl RenderObject for UVShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for UVShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if let Some(uv) = state.uv() {
            Color::new(uv.x, uv.y, 0.0)
        } else {
            Color::BLACK
        }
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
