use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::math::Vector3;
use crate::ITraceAPI;

/// Dielectric shader with Fresnel reflection/refraction and optional absorption.
pub struct GlassShader {
    eta: f32,
    f0: f32,
    color: Color,
    absorption_distance: f32,
    absorption_color: Color,
}

impl Default for GlassShader {
    fn default() -> Self {
        Self {
            eta: 1.3,
            f0: 0.0,
            color: Color::WHITE,
            absorption_distance: 0.0,
            absorption_color: Color::GRAY,
        }
    }
}

impl RenderObject for GlassShader {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.color = pl.get_color("color", self.color);
        self.eta = pl.get_float("eta", self.eta);
        self.f0 = (1.0 - self.eta) / (1.0 + self.eta);
        self.f0 *= self.f0;
        // Some legacy scenes commonly use the misspelling "absorbtion.*".
        // For parity, accept both spellings.
        let absorption_distance = pl.get_float("absorption.distance", self.absorption_distance);
        self.absorption_distance = pl.get_float("absorbtion.distance", absorption_distance);

        let absorption_color = pl.get_color("absorption.color", self.absorption_color);
        self.absorption_color = pl.get_color("absorbtion.color", absorption_color);
        true
    }
}

impl Shader for GlassShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if !state.include_specular() {
            return Color::BLACK;
        }
        state.faceforward();
        let (Some(n), Some(ray), Some(p)) = (state.normal(), state.ray(), state.point()) else { return Color::BLACK; };
        let cos = state.cos_nd();
        let inside = state.is_behind();
        let neta = if inside { self.eta } else { 1.0 / self.eta };

        let dn = 2.0 * cos;
            let refl_dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);

        let arg = 1.0 - (neta * neta * (1.0 - cos * cos));
        let tir = arg < 0.0;
        let mut refr_dir = Vector3::default();
        if !tir {
            let nk = neta * cos - arg.sqrt();
            refr_dir.x = neta * ray.dx + nk * n.x;
            refr_dir.y = neta * ray.dy + nk * n.y;
            refr_dir.z = neta * ray.dz + nk * n.z;
        }

        let cos_theta1 = Vector3::dot(n, &refl_dir);
        let cos_theta2 = -Vector3::dot(n, &refr_dir);
        let denom1 = cos_theta1 + self.eta * cos_theta2;
        let denom2 = self.eta * cos_theta1 + cos_theta2;
        let p_para = if denom1.abs() > 0.0 { (cos_theta1 - self.eta * cos_theta2) / denom1 } else { 0.0 };
        let p_perp = if denom2.abs() > 0.0 { (self.eta * cos_theta1 - cos_theta2) / denom2 } else { 0.0 };
        let kr = 0.5 * (p_para * p_para + p_perp * p_perp);
        let kt = 1.0 - kr;

        let mut absorption = None;
        if inside && self.absorption_distance > 0.0 {
            let mut a = self.absorption_color;
            a.opposite().scale(-ray.get_max() / self.absorption_distance).exp();
            absorption = Some(a);
            if a.is_black() {
                return Color::BLACK;
            }
        }

        let mut ret = Color::BLACK;
        if !tir {
            let mut refr = state.trace_refraction(crate::core::Ray::from_point_dir(p, &refr_dir), 0);
            refr.mul(&self.color).scale(kt);
            ret.add(&refr);
        }
        if !inside || tir {
                let mut refl = state.trace_reflection(crate::core::Ray::from_point_dir(p, &refl_dir), 0);
            refl.mul(&self.color).scale(kr);
            ret.add(&refl);
        }
        if let Some(abs) = absorption {
            ret.mul(&abs);
        }
        ret
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        let mut refl = self.color;
        refl.scale(self.f0);
        let mut refr = self.color;
        refr.scale(1.0 - self.f0);
        let avg_r = refl.average();
        let avg_t = refr.average();
        let rnd = state.get_random(0, 0, 1);
        if rnd < avg_r as f64 {
            state.faceforward();
            if state.is_behind() {
                return;
            }
            let (Some(n), Some(ray), Some(p)) = (state.normal(), state.ray(), state.point()) else { return; };
            let cos = state.cos_nd();
            let mut power = *power;
            power.mul(&refl).scale(1.0 / avg_r.max(1e-6));
            let dn = 2.0 * cos;
                let dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
            state.trace_reflection_photon(crate::core::Ray::from_point_dir(p, &dir), &power);
        } else if rnd < (avg_r + avg_t) as f64 {
            state.faceforward();
            let (Some(n), Some(ray), Some(p)) = (state.normal(), state.ray(), state.point()) else { return; };
            let cos = state.cos_nd();
            let neta = if state.is_behind() { self.eta } else { 1.0 / self.eta };
            let mut power = *power;
            power.mul(&refr).scale(1.0 / avg_t.max(1e-6));
            if state.is_behind() && self.absorption_distance > 0.0 {
                let mut a = self.absorption_color;
                a.opposite().scale(-ray.get_max() / self.absorption_distance).exp();
                power.mul(&a);
            }
            let arg = 1.0 - (neta * neta * (1.0 - cos * cos));
            if arg < 0.0 {
                let dn = 2.0 * cos;
                    let dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
                state.trace_reflection_photon(crate::core::Ray::from_point_dir(p, &dir), &power);
            } else {
                let nk = neta * cos - arg.sqrt();
                    // Match Java: wK=-neta, and dir = (-wK * ray) + (nK * n) => neta*ray + nK*n
                    let dir = Vector3::new(neta * ray.dx + nk * n.x, neta * ray.dy + nk * n.y, neta * ray.dz + nk * n.z);
                state.trace_refraction_photon(crate::core::Ray::from_point_dir(p, &dir), &power);
            }
        }
    }
}
