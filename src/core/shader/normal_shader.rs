use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Visualizes surface normals as RGB components in [0,1].
#[derive(Default)]
pub struct NormalShader;

impl RenderObject for NormalShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for NormalShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if let Some(n) = state.normal() {
            Color::new((n.x + 1.0) * 0.5, (n.y + 1.0) * 0.5, (n.z + 1.0) * 0.5)
        } else {
            Color::BLACK
        }
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
