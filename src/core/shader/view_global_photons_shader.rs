use crate::core::{ParameterList, RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Visualizes the stored global photon radiance.
#[derive(Default)]
pub struct ViewGlobalPhotonsShader;

impl RenderObject for ViewGlobalPhotonsShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for ViewGlobalPhotonsShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        state.faceforward();
        state.get_global_radiance()
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
