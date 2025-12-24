use std::sync::Arc;

use crate::core::{RenderObject, Shader};
use crate::core::parameter_list::ParameterList;
use crate::core::texture_cache::TextureCache;
use crate::core::texture::Texture;
use crate::image::Color;
use crate::core::ShadingState;
use crate::math::Vector3;
use crate::ITraceAPI;

/// Constant diffuse shader returning a single color.
pub struct DiffuseShader {
    color: Color,
    tex: Option<Arc<Texture>>,
}

impl Default for DiffuseShader {
    fn default() -> Self { Self { color: Color::WHITE, tex: None } }
}

impl RenderObject for DiffuseShader {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        if let Some(filename) = pl.get_optional_string("texture") {
            let path = _api.resolve_texture_path(&filename);
            self.tex = Some(TextureCache::get_texture(&path, false));
        }
        // Accept both historical 'diffuse' and the generic 'color' alias.
        let mut c = pl.get_color("diffuse", self.color);
        c = pl.get_color(ParameterList::PARAM_COLOR, c);
        self.color = c;
        true
    }
}

impl Shader for DiffuseShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let albedo = if let (Some(tex), Some(uv)) = (&self.tex, state.uv()) {
            tex.get_pixel(uv.x, uv.y)
        } else {
            self.color
        };
        state.faceforward();
        state.init_light_samples();
        state.init_caustic_samples();
        state.diffuse(albedo)
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        state.faceforward();

        let albedo = if let (Some(tex), Some(uv)) = (&self.tex, state.uv()) {
            tex.get_pixel(uv.x, uv.y)
        } else {
            self.color
        };

        // Store the photon contribution at this diffuse hit.
        let incoming = state
            .ray()
            .map(|r| Vector3::new(r.dx, r.dy, r.dz))
            .unwrap_or_default();
        state.store_photon(&incoming, power, albedo);

        // Russian roulette diffuse bounce to keep photons walking the scene.
        let avg = albedo.average();
        if avg <= 0.0 {
            return;
        }
        let rnd = state.get_random(0, 0, 1);
        if rnd < avg as f64 {
            let mut bounce_power = *power;
            bounce_power.mul(&albedo).scale(1.0 / avg.max(1e-6));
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
