use std::sync::Arc;

use crate::core::{Modifier, RenderObject, Texture, TextureCache};
use crate::core::parameter_list::ParameterList;
use crate::core::ShadingState;
use crate::math::OrthoNormalBasis;
use crate::ITraceAPI;

/// Tangent-space normal mapping modifier.
pub struct NormalMapModifier {
    normal_map: Option<Arc<Texture>>,
}

impl Default for NormalMapModifier {
    fn default() -> Self {
        Self { normal_map: None }
    }
}

impl RenderObject for NormalMapModifier {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        if let Some(filename) = pl.get_optional_string("texture") {
            let resolved = api.resolve_texture_path(&filename);
            self.normal_map = Some(TextureCache::get_texture(&resolved, true));
        }
        self.normal_map.is_some()
    }
}

impl Modifier for NormalMapModifier {
    fn modify(&self, state: &mut ShadingState) {
        let (Some(tex), Some(basis)) = (self.normal_map.as_ref(), state.basis()) else { return; };
        let (u, v) = state.uv().map(|uv| (uv.x, uv.y)).unwrap_or((state.u(), state.v()));
        let n = tex.get_normal(u, v, basis);
        state.set_normal(n);
        state.set_basis(OrthoNormalBasis::make_from_w(&n));
    }
}
