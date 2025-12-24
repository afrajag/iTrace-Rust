use crate::core::{ParameterList, RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Visualizes irradiance estimates as diffuse radiance.
#[derive(Default)]
pub struct ViewIrradianceShader;

impl RenderObject for ViewIrradianceShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for ViewIrradianceShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        state.faceforward();
        let mut irr = state.get_irradiance(&Color::WHITE);
        irr.scale(1.0 / std::f32::consts::PI);
        irr
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
