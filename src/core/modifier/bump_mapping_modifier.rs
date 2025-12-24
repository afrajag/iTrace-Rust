use std::sync::Arc;

use crate::core::{Modifier, RenderObject, Texture, TextureCache};
use crate::core::parameter_list::ParameterList;
use crate::core::ShadingState;
use crate::math::OrthoNormalBasis;
use crate::ITraceAPI;

/// Texture-based bump mapping modifier.
pub struct BumpModifier {
    bump_texture: Option<Arc<Texture>>,
    scale: f32,
}

impl Default for BumpModifier {
    fn default() -> Self {
        Self { bump_texture: None, scale: 1.0 }
    }
}

impl RenderObject for BumpModifier {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        if let Some(filename) = pl.get_optional_string("texture") {
            let resolved = api.resolve_texture_path(&filename);
            self.bump_texture = Some(TextureCache::get_texture(&resolved, true));
        }
        self.scale = pl.get_float("scale", self.scale);
        self.bump_texture.is_some()
    }
}

impl Modifier for BumpModifier {
    fn modify(&self, state: &mut ShadingState) {
        let (Some(tex), Some(basis)) = (self.bump_texture.as_ref(), state.basis()) else { return; };
        let (u, v) = state.uv().map(|uv| (uv.x, uv.y)).unwrap_or((state.u(), state.v()));
        let n = tex.get_bump(u, v, basis, self.scale);
        state.set_normal(n);
        state.set_basis(OrthoNormalBasis::make_from_w(&n));
    }
}
