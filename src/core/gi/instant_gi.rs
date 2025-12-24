use crate::core::gi::GIEngine;
use crate::core::parameter::gi::InstantGIParameter;
use crate::core::{Options, PhotonStore, Ray, Scene, ShadingState};
use crate::image::Color;
use crate::math::{Point3, Vector3};
use crate::system::{Module, UI};

pub struct InstantGI {
    num_photons: i32,
    num_sets: i32,
    c: f32,
    num_bias: i32,
    virtual_lights: Vec<Vec<PointLight>>,
}

impl Default for InstantGI {
    fn default() -> Self {
        Self {
            num_photons: 64,
            num_sets: 1,
            c: 0.00003,
            num_bias: 0,
            virtual_lights: Vec::new(),
        }
    }
}

impl GIEngine for InstantGI {
    fn get_global_radiance(&self, state: &ShadingState) -> Color {
        let (Some(p), Some(n)) = (state.point(), state.normal()) else { return Color::BLACK; };
        if self.virtual_lights.is_empty() || self.num_sets <= 0 {
            return Color::BLACK;
        }
        let set = (state.get_random(0, 1, 1) * self.num_sets as f64) as usize % self.virtual_lights.len();
        let mut max_avg_pow = 0.0f32;
        let mut min_dist = 1.0f32;
        let mut pow: Option<Color> = None;
        for vpl in &self.virtual_lights[set] {
            max_avg_pow = max_avg_pow.max(vpl.power.average());
            if Vector3::dot(n, &vpl.n) > 0.9 {
                let d = vpl.p.distance_to_squared(p);
                if d < min_dist {
                    pow = Some(vpl.power);
                    min_dist = d;
                }
            }
        }
        if let (Some(pow), true) = (pow, max_avg_pow > 0.0) {
            let mut c = pow;
            c.scale(1.0 / max_avg_pow);
            c
        } else {
            Color::BLACK
        }
    }

    fn init(&mut self, options: &mut Options, scene: &Scene) -> bool {
        self.num_photons = options.get_int(InstantGIParameter::PARAM_SAMPLES, self.num_photons);
        self.num_sets = options.get_int(InstantGIParameter::PARAM_SETS, self.num_sets);
        self.c = options.get_float(InstantGIParameter::PARAM_BIAS, self.c);
        self.num_bias = options.get_int(InstantGIParameter::PARAM_BIAS_SAMPLES, self.num_bias);
        if self.num_sets < 1 {
            self.num_sets = 1;
        }
        UI::print_info(Module::LIGHT, format!("Instant Global Illumination settings:"));
        UI::print_info(Module::LIGHT, format!("  * Samples:     {}", self.num_photons));
        UI::print_info(Module::LIGHT, format!("  * Sets:        {}", self.num_sets));
        UI::print_info(Module::LIGHT, format!("  * Bias bound:  {}", self.c));
        UI::print_info(Module::LIGHT, format!("  * Bias rays:   {}", self.num_bias));
        self.virtual_lights.clear();
        self.virtual_lights.resize(self.num_sets as usize, Vec::new());
        if self.num_photons > 0 {
            for i in 0..self.virtual_lights.len() {
                let seed = i as i32 * self.num_photons;
                let mut map = PointLightStore::new(self.num_photons);
                if !scene.calculate_photons(&mut map, "virtual", seed, options) {
                    return false;
                }
                self.virtual_lights[i] = map.virtual_lights;
                UI::print_info(Module::LIGHT, format!(
                    "Stored {} virtual point lights for set {} of {}",
                    self.virtual_lights[i].len(),
                    i + 1,
                    self.num_sets
                ));
            }
        }
        true
    }

    fn get_irradiance(&self, state: &ShadingState, diffuse_reflectance: &Color) -> Color {
        if self.virtual_lights.is_empty() || self.num_sets <= 0 {
            return Color::BLACK;
        }
        let (Some(p), Some(n)) = (state.point(), state.normal()) else { return Color::BLACK; };
        let b = std::f32::consts::PI * self.c / diffuse_reflectance.max();
        let mut irr = Color::BLACK;
        let set = (state.get_random(0, 1, 1) * self.num_sets as f64) as usize % self.virtual_lights.len();
        for vpl in &self.virtual_lights[set] {
            let r = Ray::from_points(p, &vpl.p);
            let dot_nl_d = -(r.dx * vpl.n.x + r.dy * vpl.n.y + r.dz * vpl.n.z);
            let dot_nd = r.dx * n.x + r.dy * n.y + r.dz * n.z;
            if dot_nl_d > 0.0 && dot_nd > 0.0 {
                let r2 = r.get_max() * r.get_max();
                let opacity = state.trace_shadow(&r);
                let mut power = Color::BLACK;
                Color::blend_mask(&vpl.power, &Color::BLACK, &opacity, &mut power);
                let g = (dot_nd * dot_nl_d) / r2;
                irr.madd(0.25 * g.min(b), &power);
            }
        }
        let nb = if state.diffuse_depth() == 0 || self.num_bias <= 0 { self.num_bias } else { 1 };
        if nb <= 0 {
            return irr;
        }
        let Some(onb) = state.basis() else { return irr; };
        let mut w = Vector3::default();
        let scale = std::f32::consts::PI / nb as f32;
        for i in 0..nb {
            let xi = state.get_random(i, 0, nb) as f32;
            let xj = state.get_random(i, 1, nb) as f32;
            let phi = xi * 2.0 * std::f32::consts::PI;
            let cos_phi = phi.cos();
            let sin_phi = phi.sin();
            let sin_theta = xj.sqrt();
            let cos_theta = (1.0 - xj).sqrt();
            w.x = cos_phi * sin_theta;
            w.y = sin_phi * sin_theta;
            w.z = cos_theta;
            let dir = onb.transform(&w);
            let mut r = Ray::from_point_dir(p, &dir);
            r.set_max((cos_theta / b).sqrt());
            if let Some(mut temp) = state.trace_final_gather(r, i) {
                let inst_ptr = temp.instance_ptr();
                if !inst_ptr.is_null() {
                    // Safety: pointer originates from the scene's owned instance list.
                    unsafe { (&*inst_ptr).prepare_shading_state(&mut temp) };
                }
                if let Some(shader) = temp.shader().cloned() {
                    let dist = temp.ray().map(|ray| ray.get_max()).unwrap_or(0.0);
                    let r2 = dist * dist;
                    let cos_theta_y = -Vector3::dot(&dir, temp.normal().unwrap_or(&Vector3::default()));
                    if cos_theta_y > 0.0 {
                        let g = (cos_theta * cos_theta_y) / r2.max(1e-9);
                        if g > b {
                            irr.madd(scale * (g - b) / g, &shader.get_radiance(&mut temp));
                        }
                    }
                }
            }
        }
        irr
    }
}

#[derive(Clone, Copy)]
struct PointLight {
    p: Point3,
    n: Vector3,
    power: Color,
}

struct PointLightStore {
    virtual_lights: Vec<PointLight>,
    num_photons: i32,
}

impl PointLightStore {
    fn new(num_photons: i32) -> Self {
        Self { virtual_lights: Vec::new(), num_photons }
    }
}

impl PhotonStore for PointLightStore {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn num_emit(&self) -> i32 { self.num_photons }

    fn prepare(&mut self, _options: &mut Options, _scene_bounds: &crate::math::BoundingBox) {}

    fn store(&mut self, state: &ShadingState, _dir: &Vector3, power: &Color, _diffuse: &Color) {
        let Some(p) = state.point().copied() else { return; };
        let Some(mut n) = state.normal().copied() else { return; };
        // Avoid cloning the full shading state; we only need a faceforwarded normal.
        if let Some(ray) = state.ray() {
            let d = Vector3::new(ray.dx, ray.dy, ray.dz);
            if Vector3::dot(&n, &d) > 0.0 {
                n = Vector3::new(-n.x, -n.y, -n.z);
            }
        }
        let vpl = PointLight { p, n, power: *power };
        self.virtual_lights.push(vpl);
    }

    fn clone_empty(&self) -> Box<dyn PhotonStore> {
        Box::new(PointLightStore::new(self.num_photons))
    }

    fn merge_from(&mut self, other: &dyn PhotonStore) {
        let Some(other) = other.as_any().downcast_ref::<PointLightStore>() else {
            return;
        };
        self.virtual_lights.extend_from_slice(&other.virtual_lights);
    }

    fn init(&mut self) {}

    fn allow_diffuse_bounced(&self) -> bool { true }
    fn allow_reflection_bounced(&self) -> bool { true }
    fn allow_refraction_bounced(&self) -> bool { true }
}
