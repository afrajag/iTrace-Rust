use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Simple cosine shader returning a grayscale value based on the viewing angle.
#[derive(Default)]
pub struct SimpleShader;

impl RenderObject for SimpleShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for SimpleShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        match (state.normal(), state.ray()) {
            (Some(n), Some(ray)) => {
                let v = ray.dot_vec(n).abs();
                Color::gray(v)
            }
            _ => Color::BLACK,
        }
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
