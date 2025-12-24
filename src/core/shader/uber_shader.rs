use std::sync::Arc;

use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::texture_cache::TextureCache;
use crate::image::Color;
use crate::math::{MathUtils, OrthoNormalBasis, Vector3};
use crate::ITraceAPI;

/// Combined diffuse/specular shader with optional texture maps and glossy exponent.
pub struct UberShader {
    diff: Color,
    spec: Color,
    diffmap: Option<Arc<crate::core::texture::Texture>>,
    specmap: Option<Arc<crate::core::texture::Texture>>,
    diff_blend: f32,
    spec_blend: f32,
    glossyness: f32,
    num_samples: i32,
}

impl Default for UberShader {
    fn default() -> Self {
        Self {
            diff: Color::GRAY,
            spec: Color::GRAY,
            diffmap: None,
            specmap: None,
            diff_blend: 1.0,
            spec_blend: 1.0,
            glossyness: 0.0,
            num_samples: 4,
        }
    }
}

impl RenderObject for UberShader {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        self.diff = pl.get_color("diffuse", self.diff);
        self.spec = pl.get_color("specular", self.spec);
        if let Some(filename) = pl.get_optional_string("diffuse.texture") {
            let path = api.resolve_texture_path(&filename);
            self.diffmap = Some(TextureCache::get_texture(&path, false));
        }
        if let Some(filename) = pl.get_optional_string("specular.texture") {
            let path = api.resolve_texture_path(&filename);
            self.specmap = Some(TextureCache::get_texture(&path, false));
        }
        self.diff_blend = MathUtils::clamp_f(pl.get_float("diffuse.blend", self.diff_blend), 0.0, 1.0);
        self.spec_blend = MathUtils::clamp_f(pl.get_float("specular.blend", self.spec_blend), 0.0, 1.0);
        self.glossyness = MathUtils::clamp_f(pl.get_float("glossyness", self.glossyness), 0.0, 1.0);
        self.num_samples = pl.get_int("samples", self.num_samples);
        true
    }
}

impl UberShader {
    fn get_diffuse(&self, state: &ShadingState) -> Color {
        if let (Some(tex), Some(uv)) = (self.diffmap.as_ref(), state.uv()) {
            let mut blended = Color::BLACK;
            Color::blend(&self.diff, &tex.get_pixel(uv.x, uv.y), self.diff_blend, &mut blended);
            blended
        } else {
            self.diff
        }
    }

    fn get_specular(&self, state: &ShadingState) -> Color {
        if let (Some(tex), Some(uv)) = (self.specmap.as_ref(), state.uv()) {
            let mut blended = Color::BLACK;
            Color::blend(&self.spec, &tex.get_pixel(uv.x, uv.y), self.spec_blend, &mut blended);
            blended
        } else {
            self.spec
        }
    }
}

impl Shader for UberShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        state.faceforward();
        state.init_light_samples();
        state.init_caustic_samples();
        let diff = self.get_diffuse(state);
        let mut lr = state.diffuse(diff);
        if !state.include_specular() {
            return lr;
        }
        if self.glossyness == 0.0 {
            let Some(n) = state.normal() else { return lr; };
            if let (Some(ray), Some(p)) = (state.ray(), state.point()) {
                let mut cos = state.cos_nd();
                let dn = 2.0 * cos;
                let ref_dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
                let ref_ray = crate::core::Ray::from_point_dir(p, &ref_dir);
                cos = 1.0 - cos;
                let cos2 = cos * cos;
                let cos5 = cos2 * cos2 * cos;
                let spec = self.get_specular(state);
                let mut ret = Color::WHITE;
                ret.sub(&spec);
                ret.scale(cos5);
                ret.add(&spec);
                let mut reflected = state.trace_reflection(ref_ray, 0);
                reflected.mul(&ret);
                lr.add(&reflected);
            }
            lr
        } else {
            lr.add(&state.specular_phong(self.get_specular(state), 2.0 / self.glossyness, self.num_samples));
            lr
        }
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        state.faceforward();
        let diffuse = self.get_diffuse(state);
        let specular = self.get_specular(state);
        state.store_photon(
            &state
                .ray()
                .map(|r| Vector3::new(r.dx, r.dy, r.dz))
                .unwrap_or_default(),
            power,
            diffuse,
        );
        let d = diffuse.average();
        let r = specular.average();
        let rnd = state.get_random(0, 0, 1);
        if rnd < d as f64 {
            let mut power = *power;
            power.mul(&diffuse).scale(1.0 / d.max(1e-6));
            let onb = state
                .basis()
                .cloned()
                .unwrap_or_else(|| OrthoNormalBasis::make_from_w(state.normal().unwrap()));
            let u = 2.0 * std::f64::consts::PI * rnd / d.max(1e-6) as f64;
            let v = state.get_random(0, 1, 1);
            let s = v.sqrt() as f32;
            let s1 = (1.0 - v as f32).sqrt();
            let w = Vector3::new((u.cos() as f32) * s, (u.sin() as f32) * s, s1);
            let w_in = w;
            let mut w_world = Vector3::default();
            onb.transform_into(&w_in, &mut w_world);
            let p = state.point().cloned();
            if let Some(p) = p.as_ref() {
                state.trace_diffuse_photon(crate::core::Ray::from_point_dir(p, &w_world), &power);
            }
        } else if rnd < (d + r) as f64 {
            if self.glossyness == 0.0 {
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
            } else {
                let mut power = *power;
                power.mul(&specular).scale(1.0 / r.max(1e-6));
                let onb = state.basis().cloned();
                let p = state.point().cloned();
                if let (Some(onb), Some(p)) = (onb.as_ref(), p.as_ref()) {
                    let u = 2.0 * std::f64::consts::PI * (rnd - r as f64) / r.max(1e-6) as f64;
                    let v = state.get_random(0, 1, 1);
                    let s = v.powf(1.0 / ((1.0 / self.glossyness as f64) + 1.0)) as f32;
                    let s1 = (1.0 - s * s).sqrt();
                    let w = Vector3::new((u.cos() as f32) * s1, (u.sin() as f32) * s1, s);
                    let w_world = onb.transform(&w);
                    state.trace_reflection_photon(crate::core::Ray::from_point_dir(p, &w_world), &power);
                }
            }
        }
    }
}
