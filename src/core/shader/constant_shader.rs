use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Shader returning a constant color regardless of lighting.
pub struct ConstantShader {
    color: Color,
}

impl Default for ConstantShader {
    fn default() -> Self { Self { color: Color::WHITE } }
}

impl RenderObject for ConstantShader {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.color = pl.get_color(ParameterList::PARAM_COLOR, self.color);
        true
    }
}

impl Shader for ConstantShader {
    fn get_radiance(&self, _state: &mut ShadingState) -> Color { self.color }
    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
