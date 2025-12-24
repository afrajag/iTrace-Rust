use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::parameter_list::ParameterList;
use crate::image::Color;
use crate::ITraceAPI;

/// Debug view shaders.
///
/// These return stored GI contributions when available.
pub enum ViewKind {
    Caustics,
    Global,
    Irradiance,
}

pub struct ViewShader {
    kind: ViewKind,
}

impl ViewShader {
    pub fn new(kind: ViewKind) -> Self {
        Self { kind }
    }
}

impl RenderObject for ViewShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        true
    }
}

impl Shader for ViewShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        match self.kind {
            ViewKind::Caustics => state.get_caustic_radiance().unwrap_or(Color::BLACK),
            ViewKind::Global => state.get_global_radiance(),
            ViewKind::Irradiance => state.get_irradiance(&Color::WHITE),
        }
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
