use crate::core::parameter_list::ParameterList;
use crate::core::{RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::math::Vector3;
use crate::ITraceAPI;

/// Perfect mirror shader with Fresnel tint.
pub struct MirrorShader {
    color: Color,
}

impl Default for MirrorShader {
    fn default() -> Self {
        Self { color: Color::WHITE }
    }
}

impl RenderObject for MirrorShader {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        // Accept both 'color' and 'refl' alias from sample scenes.
        let refl = pl.get_color("refl", self.color);
        self.color = pl.get_color("color", refl);
        true
    }
}

impl Shader for MirrorShader {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if !state.include_specular() {
            return Color::BLACK;
        }
        state.faceforward();
        let cos = state.cos_nd();
        let dn = 2.0 * cos;
        let (Some(n), Some(ray), Some(p)) = (state.normal(), state.ray(), state.point()) else { return Color::BLACK; };
        let ref_dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
        let ref_ray = crate::core::Ray::from_point_dir(p, &ref_dir);

        let c = 1.0 - cos;
        let cos2 = c * c;
        let cos5 = cos2 * cos2 * c;
        let mut ret = Color::WHITE;
        ret.sub(&self.color).scale(cos5).add(&self.color);
        let reflected = state.trace_reflection(ref_ray, 0);
        ret.mul(&reflected);
        ret
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        let avg = self.color.average();
        let rnd = state.get_random(0, 0, 1);
        if rnd >= avg as f64 {
            return;
        }
        state.faceforward();
        let (Some(n), Some(ray), Some(p)) = (state.normal(), state.ray(), state.point()) else { return; };
        let cos = state.cos_nd();
        let mut power = *power;
        power.mul(&self.color).scale(1.0 / avg.max(1e-6));
        let dn = 2.0 * cos;
        let dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
        state.trace_reflection_photon(crate::core::Ray::from_point_dir(p, &dir), &power);
    }
}
