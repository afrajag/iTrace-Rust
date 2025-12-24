use std::sync::Arc;

use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::core::texture_cache::TextureCache;
use crate::image::Color;
use crate::math::{OrthoNormalBasis, Vector3};
use crate::ITraceAPI;

/// Anisotropic Ward shader with texture-driven diffuse component.
pub struct TexturedWardShader {
    rho_s: Color,
    alpha_x: f32,
    alpha_y: f32,
    num_rays: i32,
    tex: Option<Arc<crate::core::texture::Texture>>,
}

impl Default for TexturedWardShader {
    fn default() -> Self {
        Self { rho_s: Color::GRAY, alpha_x: 1.0, alpha_y: 1.0, num_rays: 4, tex: None }
    }
}

impl RenderObject for TexturedWardShader {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        self.rho_s = pl.get_color("specular", self.rho_s);
        self.alpha_x = pl.get_float("roughnessX", self.alpha_x);
        self.alpha_y = pl.get_float("roughnessY", self.alpha_y);
        self.num_rays = pl.get_int("samples", self.num_rays);
        if let Some(filename) = pl.get_optional_string("texture") {
            let path = api.resolve_texture_path(&filename);
            self.tex = Some(TextureCache::get_texture(&path, false));
        }
        self.tex.is_some()
    }
}

impl TexturedWardShader {
    fn sample_diffuse(&self, state: &ShadingState) -> Option<Color> {
        let tex = self.tex.as_ref()?;
        let uv = state.uv()?;
        Some(tex.get_pixel(uv.x, uv.y))
    }

    fn sample_phi(&self, r1: f64) -> f32 {
        let a = self.alpha_y as f64 / self.alpha_x as f64;
        let phi = if r1 < 0.25 {
            let val = 4.0 * r1;
            (a * (std::f64::consts::FRAC_PI_2 * val).tan()).atan()
        } else if r1 < 0.5 {
            let val = 1.0 - 4.0 * (0.5 - r1);
            let mut p = (a * (std::f64::consts::FRAC_PI_2 * val).tan()).atan();
            p = std::f64::consts::PI - p;
            p
        } else if r1 < 0.75 {
            let val = 4.0 * (r1 - 0.5);
            let mut p = (a * (std::f64::consts::FRAC_PI_2 * val).tan()).atan();
            p += std::f64::consts::PI;
            p
        } else {
            let val = 1.0 - 4.0 * (1.0 - r1);
            let mut p = (a * (std::f64::consts::FRAC_PI_2 * val).tan()).atan();
            p = 2.0 * std::f64::consts::PI - p;
            p
        };
        phi as f32
    }

    fn brdf(&self, i: &Vector3, o: &Vector3, basis: &OrthoNormalBasis) -> f32 {
        let mut fr = 4.0 * std::f32::consts::PI * self.alpha_x * self.alpha_y;
        let p = basis.untransform_z(i) * basis.untransform_z(o);
        if p > 0.0 {
            fr *= p.sqrt();
        } else {
            fr = 0.0;
        }

        let mut h_sum = Vector3::default();
        Vector3::add(i, o, &mut h_sum);
        let mut h = Vector3::default();
        basis.untransform_into(&h_sum, &mut h);
        let mut hx = h.x / self.alpha_x;
        hx *= hx;
        let mut hy = h.y / self.alpha_y;
        hy *= hy;
        let hn = h.z * h.z;
        if fr > 0.0 {
            fr = (-(hx + hy) / hn).exp() / fr;
        }
        fr
    }
}

impl Shader for TexturedWardShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        state.faceforward();

        let Some(n) = state.normal().cloned() else { return Color::BLACK; };
        let onb = state
            .basis()
            .cloned()
            .unwrap_or_else(|| OrthoNormalBasis::make_from_w(&n));

        state.init_light_samples();
        state.init_caustic_samples();

        let mut lr = Color::BLACK;

        if state.include_specular() {
            let Some(ray) = state.ray() else { return lr; };
            let incoming = Vector3::new(-ray.dx, -ray.dy, -ray.dz);

            for sample in state.samples() {
                if !sample.is_valid() {
                    continue;
                }
                let cos_nl = sample.dot(&n);
                if cos_nl <= 0.0 {
                    continue;
                }
                let fr = sample
                    .shadow_ray()
                    .map(|sr| self.brdf(&incoming, &sr.direction(), &onb))
                    .unwrap_or(0.0);
                if fr > 0.0 {
                    if let Some(ls) = sample.specular_radiance() {
                        lr.madd(cos_nl * fr, ls);
                    }
                }
            }

            if self.num_rays > 0 {
                let n_rays = if state.depth() == 0 { self.num_rays } else { 1 };
                for i in 0..n_rays {
                    let r1 = state.get_random(i, 0, n_rays);
                    let r2 = state.get_random(i, 1, n_rays);

                    let phi = self.sample_phi(r1);

                    let cos_phi = phi.cos();
                    let sin_phi = phi.sin();

                    let denom = (cos_phi * cos_phi) / (self.alpha_x * self.alpha_x)
                        + (sin_phi * sin_phi) / (self.alpha_y * self.alpha_y);
                    let theta = ((-((1.0 - r2).ln()) / denom as f64).sqrt()).atan() as f32;

                    let sin_theta = theta.sin();
                    let cos_theta = theta.cos();

                    let mut h = Vector3::new(sin_theta * cos_phi, sin_theta * sin_phi, cos_theta);
                    h = onb.transform(&h);

                    let ih = Vector3::dot(&h, &incoming);
                    let o = Vector3::new(
                        2.0 * ih * h.x - incoming.x,
                        2.0 * ih * h.y - incoming.y,
                        2.0 * ih * h.z - incoming.z,
                    );

                    let no = onb.untransform_z(&o);
                    let ni = onb.untransform_z(&incoming);
                    let w = ih * cos_theta * cos_theta * cos_theta * (no / ni).abs().sqrt();

                    if let Some(p) = state.point() {
                        let r = crate::core::Ray::from_point_dir(p, &o);
                        lr.madd((w / n_rays as f32) as f32, &state.trace_glossy(r, i));
                    }
                }
            }
            lr.mul(&self.rho_s);
        }

        if let Some(diff) = self.sample_diffuse(state) {
            lr.add(&state.diffuse(diff));
        }
        lr
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        let Some(diffuse) = self.sample_diffuse(state) else { return; };
        state.faceforward();
        state.store_photon(
            &state
                .ray()
                .map(|r| Vector3::new(r.dx, r.dy, r.dz))
                .unwrap_or_default(),
            power,
            diffuse,
        );

        let avg_d = diffuse.average();
        let avg_s = self.rho_s.average();
        let rnd = state.get_random(0, 0, 1);
        if rnd < avg_d as f64 {
            let mut power = *power;
            power.mul(&diffuse).scale(1.0 / avg_d.max(1e-6));
            let onb = state.basis().cloned();
            let p = state.point().cloned();
            if let (Some(onb), Some(p)) = (onb, p.as_ref()) {
                let u = 2.0 * std::f64::consts::PI * rnd / avg_d.max(1e-6) as f64;
                let v = state.get_random(0, 1, 1);
                let s = v.sqrt() as f32;
                let s1 = (1.0 - v as f32).sqrt();
                let w = Vector3::new((u.cos() as f32) * s, (u.sin() as f32) * s, s1);
                let w_in = w;
                let mut w_world = Vector3::default();
                onb.transform_into(&w_in, &mut w_world);
                state.trace_diffuse_photon(crate::core::Ray::from_point_dir(p, &w_world), &power);
            }
        } else if rnd < (avg_d + avg_s) as f64 {
            let mut power = *power;
            power.mul(&self.rho_s).scale(1.0 / avg_s.max(1e-6));
            let onb = state.basis().cloned();
            let ray = state.ray().copied();
            let p = state.point().cloned();
            if let (Some(onb), Some(ray), Some(p)) = (onb.as_ref(), ray, p.as_ref()) {
                let incoming = Vector3::new(-ray.dx, -ray.dy, -ray.dz);
                let r1 = rnd / avg_s.max(1e-6) as f64;
                let r2 = state.get_random(0, 1, 1);

                let phi = self.sample_phi(r1);

                let cos_phi = phi.cos();
                let sin_phi = phi.sin();

                let denom = (cos_phi * cos_phi) / (self.alpha_x * self.alpha_x)
                    + (sin_phi * sin_phi) / (self.alpha_y * self.alpha_y);
                let theta = ((-((1.0 - r2).ln()) / denom as f64).sqrt()).atan() as f32;

                let sin_theta = theta.sin();
                let cos_theta = theta.cos();

                let mut h = Vector3::new(sin_theta * cos_phi, sin_theta * sin_phi, cos_theta);
                h = onb.transform(&h);

                let ih = Vector3::dot(&h, &incoming);
                let o = Vector3::new(
                    2.0 * ih * h.x - incoming.x,
                    2.0 * ih * h.y - incoming.y,
                    2.0 * ih * h.z - incoming.z,
                );

                let r = crate::core::Ray::from_point_dir(p, &o);
                state.trace_reflection_photon(r, &power);
            }
        }
    }
}
