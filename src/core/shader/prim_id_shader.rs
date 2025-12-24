use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::ITraceAPI;

/// Assigns fixed colors to primitives cycling through a small palette.
#[derive(Default)]
pub struct PrimIDShader;

const BORDERS: [Color; 6] = [
    Color::RED,
    Color::GREEN,
    Color::BLUE,
    Color::YELLOW,
    Color::CYAN,
    Color::MAGENTA,
];

impl RenderObject for PrimIDShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for PrimIDShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let f = if let (Some(n), Some(ray)) = (state.normal(), state.ray()) {
            ray.dot_vec(n).abs()
        } else {
            1.0
        };
        let idx = (state.primitive_id().rem_euclid(BORDERS.len() as i32)) as usize;
        let mut c = BORDERS[idx];
        c.scale(f);
        c
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
