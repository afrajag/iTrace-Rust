use crate::core::{ParameterList, RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Visualizes caustic photon contributions as diffuse radiance.
#[derive(Default)]
pub struct ViewCausticsShader;

impl RenderObject for ViewCausticsShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for ViewCausticsShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        state.faceforward();
        state.init_caustic_samples();
        let mut lr = Color::BLACK;
        if let Some(n) = state.normal() {
            for sample in state.samples() {
                let cos_nl = sample.dot(n);
                if cos_nl > 0.0 {
                    if let Some(ld) = sample.diffuse_radiance() {
                        lr.madd(cos_nl, ld);
                    }
                }
            }
        }
        *lr.scale(1.0 / std::f32::consts::PI)
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
