use std::sync::Arc;

use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::texture_cache::TextureCache;
use crate::image::Color;
use crate::math::Vector3;
use crate::ITraceAPI;

/// Diffuse shader sampling a texture for albedo.
pub struct TexturedDiffuseShader {
    tex: Option<Arc<crate::core::texture::Texture>>,
}

impl Default for TexturedDiffuseShader {
    fn default() -> Self { Self { tex: None } }
}

impl RenderObject for TexturedDiffuseShader {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        if let Some(filename) = pl.get_optional_string("texture") {
            let path = api.resolve_texture_path(&filename);
            self.tex = Some(TextureCache::get_texture(&path, false));
        }
        self.tex.is_some()
    }
}

impl Shader for TexturedDiffuseShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let Some(tex) = &self.tex else { return Color::BLACK; };
        let Some(uv) = state.uv().copied() else { return Color::BLACK; };
        state.faceforward();
        state.init_light_samples();
        state.init_caustic_samples();
        state.diffuse(tex.get_pixel(uv.x, uv.y))
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        let (Some(tex), Some(uv)) = (&self.tex, state.uv()) else { return; };
        let diff = tex.get_pixel(uv.x, uv.y);
        state.faceforward();

        // Deposit photon energy at this textured diffuse hit.
        let incoming = state
            .ray()
            .map(|r| Vector3::new(r.dx, r.dy, r.dz))
            .unwrap_or_default();
        state.store_photon(&incoming, power, diff);

        let avg = diff.average();
        if avg <= 0.0 {
            return;
        }
        let rnd = state.get_random(0, 0, 1);
        if rnd < avg as f64 {
            let mut bounce_power = *power;
            bounce_power.mul(&diff).scale(1.0 / avg.max(1e-6));
            let onb = state.basis().cloned();
            let p = state.point().cloned();
            if let (Some(onb), Some(p)) = (onb, p.as_ref()) {
                let u = 2.0 * std::f64::consts::PI * rnd / avg.max(1e-6) as f64;
                let v = state.get_random(0, 1, 1);
                let s = v.sqrt() as f32;
                let s1 = (1.0 - v as f32).sqrt();
                let mut w = Vector3::new((u.cos() as f32) * s, (u.sin() as f32) * s, s1);
                let w_in = w;
                onb.transform_into(&w_in, &mut w);
                state.trace_diffuse_photon(crate::core::Ray::from_point_dir(p, &w), &bounce_power);
            }
        }
    }
}
