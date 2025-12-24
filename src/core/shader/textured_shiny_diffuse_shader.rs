use std::sync::Arc;

use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::texture_cache::TextureCache;
use crate::image::Color;
use crate::math::Vector3;
use crate::ITraceAPI;

/// Shiny diffuse shader that pulls its albedo from a texture map.
pub struct TexturedShinyDiffuseShader {
    refl: f32,
    tex: Option<Arc<crate::core::texture::Texture>>,
}

impl Default for TexturedShinyDiffuseShader {
    fn default() -> Self {
        Self { refl: 0.5, tex: None }
    }
}

impl RenderObject for TexturedShinyDiffuseShader {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        self.refl = pl.get_float("shiny", self.refl);
        if let Some(filename) = pl.get_optional_string("texture") {
            let path = api.resolve_texture_path(&filename);
            self.tex = Some(TextureCache::get_texture(&path, false));
        }
        self.tex.is_some()
    }
}

impl Shader for TexturedShinyDiffuseShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let Some(tex) = &self.tex else { return Color::BLACK; };
        let Some(uv) = state.uv().copied() else { return Color::BLACK; };
        let diff = tex.get_pixel(uv.x, uv.y);

        state.faceforward();
        state.init_light_samples();
        state.init_caustic_samples();
        let mut lr = state.diffuse(diff);
        let Some(n) = state.normal() else { return lr; };
        if !state.include_specular() {
            return lr;
        }
        if let (Some(ray), Some(p)) = (state.ray(), state.point()) {
            let cos = state.cos_nd();
            let dn = 2.0 * cos;
            let ref_dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
            let ref_ray = crate::core::Ray::from_point_dir(p, &ref_dir);

            let c = 1.0 - cos;
            let cos2 = c * c;
            let cos5 = cos2 * cos2 * c;

            let mut ret = Color::WHITE;
            let mut r = diff;
            r.scale(self.refl);
            ret.sub(&r).scale(cos5).add(&r);
            lr.add(&ret.mul(&state.trace_reflection(ref_ray, 0)));
        }
        lr
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        let Some(tex) = &self.tex else { return; };
        let Some(uv) = state.uv().copied() else { return; };
        state.faceforward();
        let diffuse = tex.get_pixel(uv.x, uv.y);
        state.store_photon(
            &state
                .ray()
                .map(|r| Vector3::new(r.dx, r.dy, r.dz))
                .unwrap_or_default(),
            power,
            diffuse,
        );
        let d = diffuse.average();
        let r = d * self.refl;
        let rnd = state.get_random(0, 0, 1);
        if rnd < d as f64 {
            let mut power = *power;
            power.mul(&diffuse).scale(1.0 / d.max(1e-6));
            let onb = state.basis().cloned();
            let p = state.point().cloned();
            if let (Some(onb), Some(p)) = (onb, p.as_ref()) {
                let u = 2.0 * std::f64::consts::PI * rnd / d.max(1e-6) as f64;
                let v = state.get_random(0, 1, 1);
                let s = v.sqrt() as f32;
                let s1 = (1.0 - v as f32).sqrt();
                let mut w = Vector3::new((u.cos() as f32) * s, (u.sin() as f32) * s, s1);
                let w_in = w;
                onb.transform_into(&w_in, &mut w);
                state.trace_diffuse_photon(crate::core::Ray::from_point_dir(p, &w), &power);
            }
        } else if rnd < (d + r) as f64 {
            let n = state.normal().copied();
            let ray = state.ray().copied();
            let p = state.point().cloned();
            if let (Some(n), Some(ray), Some(p)) = (n, ray, p.as_ref()) {
                let cos = -Vector3::dot(&n, &Vector3::new(ray.dx, ray.dy, ray.dz));
                let mut power = *power;
                power.mul(&diffuse).scale(1.0 / d.max(1e-6));
                let dn = 2.0 * cos;
                let dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
                state.trace_reflection_photon(crate::core::Ray::from_point_dir(p, &dir), &power);
            }
        }
    }
}
