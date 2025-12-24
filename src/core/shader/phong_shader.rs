use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::math::Vector3;
use crate::ITraceAPI;

/// Phong shader with diffuse and glossy lobe.
pub struct PhongShader {
    diff: Color,
    spec: Color,
    power: f32,
    num_rays: i32,
}

impl Default for PhongShader {
    fn default() -> Self {
        Self {
            diff: Color::GRAY,
            spec: Color::GRAY,
            power: 20.0,
            num_rays: 4,
        }
    }
}

impl RenderObject for PhongShader {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.diff = pl.get_color("diffuse", self.diff);
        self.spec = pl.get_color("specular", self.spec);
        self.power = pl.get_float("power", self.power);
        self.num_rays = pl.get_int("samples", self.num_rays);
        true
    }
}

impl Shader for PhongShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        state.faceforward();
        state.init_light_samples();
        state.init_caustic_samples();
        let mut result = state.diffuse(self.diff);
        result.add(&state.specular_phong(self.spec, self.power, self.num_rays));
        result
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        state.faceforward();
        let d = self.diff;
        state.store_photon(
            &state
                .ray()
                .map(|r| Vector3::new(r.dx, r.dy, r.dz))
                .unwrap_or_default(),
            power,
            d,
        );
        let avg_d = d.average();
        let avg_s = self.spec.average();
        let rnd = state.get_random(0, 0, 1);
        if rnd < avg_d as f64 {
            let mut power = *power;
            power.mul(&d).scale(1.0 / avg_d);
            let onb = state.basis().cloned();
            let p = state.point().cloned();
            if let (Some(onb), Some(p)) = (onb, p.as_ref()) {
                let u = 2.0 * std::f64::consts::PI * rnd / avg_d as f64;
                let v = state.get_random(0, 1, 1);
                let s = v.sqrt() as f32;
                let s1 = (1.0 - v as f32).sqrt();
                let mut w = Vector3::new((u.cos() as f32) * s, (u.sin() as f32) * s, s1);
                let w_in = w;
                onb.transform_into(&w_in, &mut w);
                state.trace_diffuse_photon(crate::core::Ray::from_point_dir(
                    p,
                    &w,
                ), &power);
            }
        } else if rnd < (avg_d + avg_s) as f64 {
            let mut power = *power;
            if let (Some(_n), Some(_ray)) = (state.normal(), state.ray()) {
                power.mul(&self.spec).scale(1.0 / avg_s.max(1e-6));
                let onb = state.basis().cloned();
                let p = state.point().cloned();
                if let (Some(onb), Some(p)) = (onb, p.as_ref()) {
                    let u = 2.0
                        * std::f64::consts::PI
                        * ((rnd - avg_d as f64) / avg_s.max(1e-6) as f64);
                    let v = state.get_random(0, 1, 1);
                    let s = (v.powf(1.0 / (self.power + 1.0) as f64)) as f32;
                    let s1 = (1.0 - s * s).sqrt();
                    let mut w = Vector3::new((u.cos() as f32) * s1, (u.sin() as f32) * s1, s);
                    let w_in = w;
                    onb.transform_into(&w_in, &mut w);
                    state.trace_reflection_photon(
                        crate::core::Ray::from_point_dir(p, &w),
                        &power,
                    );
                }
            }
        }
    }
}
