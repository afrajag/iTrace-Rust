use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::math::{OrthoNormalBasis, Vector3};
use crate::ITraceAPI;

/// Fast gray diffuse shader used for preview rendering.
#[derive(Default)]
pub struct QuickGrayShader;

impl RenderObject for QuickGrayShader {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Shader for QuickGrayShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if state.normal().is_none() {
            if let Some(shader) = state.shader().cloned() {
                let self_ptr = self as *const _ as *const ();
                let other_ptr = shader.as_ref() as *const _ as *const ();
                if self_ptr != other_ptr {
                    return shader.get_radiance(state);
                }
            }
            return Color::BLACK;
        }
        state.faceforward();
        state.init_light_samples();
        state.init_caustic_samples();
        state.diffuse(Color::GRAY)
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        if let (Some(n), Some(ray)) = (state.normal().cloned(), state.ray().cloned()) {
            if Vector3::dot(&n, &Vector3::new(ray.dx, ray.dy, ray.dz)) > 0.0 {
                let mut n_mut = n;
                n_mut.negate();
                state.set_normal(n_mut);
                if let Some(mut g) = state.geo_normal().cloned() {
                    g.negate();
                    state.set_geo_normal(g);
                }
            }
        }
        let diffuse = Color::GRAY;
        if let Some(ray) = state.ray() {
            state.store_photon(&ray.direction(), power, diffuse);
        }
        let avg = diffuse.average();
        let rnd = state.get_random(0, 0, 1);
        if rnd < avg as f64 {
            let mut power = *power;
            power.mul(&diffuse).scale(1.0 / avg.max(1e-6));
            let onb = state
                .basis()
                .cloned()
                .unwrap_or_else(|| OrthoNormalBasis::make_from_w(state.normal().unwrap()));
            let u = 2.0 * std::f64::consts::PI * rnd / avg.max(1e-6) as f64;
            let v = state.get_random(0, 1, 1);
            let s = v.sqrt() as f32;
            let s1 = (1.0 - v as f32).sqrt();
            let mut w = Vector3::new((u.cos() as f32) * s, (u.sin() as f32) * s, s1);
            let w_in = w;
            onb.transform_into(&w_in, &mut w);
            if let Some(p) = state.point() {
                state.trace_diffuse_photon(crate::core::Ray::from_point_dir(p, &w), &power);
            }
        }
    }
}
