use std::sync::RwLock;

use crate::core::gi::GIEngine;
use crate::core::parameter::gi::IrrCacheGIParameter;
use crate::core::{GlobalPhotonMapInterface, Options, Ray, Scene, ShadingState};
use crate::image::Color;
use crate::math::{MathUtils, Point3, Vector3};
use crate::plugin_registry::PluginRegistry;
use crate::system::{Module, UI};

pub struct IrradianceCacheGIEngine {
    samples: i32,
    tolerance: f32,
    inv_tolerance: f32,
    min_spacing: f32,
    max_spacing: f32,
    root: RwLock<Node>,
    global_photon_map: Option<Box<dyn GlobalPhotonMapInterface>>, // created at init
}

impl Default for IrradianceCacheGIEngine {
    fn default() -> Self {
        Self {
            samples: 256,
            tolerance: 0.05,
            inv_tolerance: 1.0 / 0.05,
            min_spacing: 0.05,
            max_spacing: 5.0,
            root: RwLock::new(Node::new(Point3::default(), 1.0)),
            global_photon_map: None,
        }
    }
}

impl GIEngine for IrradianceCacheGIEngine {
    fn init(&mut self, options: &mut Options, scene: &Scene) -> bool {
        self.samples = options.get_int(IrrCacheGIParameter::PARAM_SAMPLES, self.samples).max(0);
        self.tolerance = options.get_float(IrrCacheGIParameter::PARAM_TOLERANCE, self.tolerance);
        self.inv_tolerance = if self.tolerance != 0.0 { 1.0 / self.tolerance } else { 0.0 };
        self.min_spacing = options.get_float(IrrCacheGIParameter::PARAM_MIN_SPACING, self.min_spacing).max(0.001);
        self.max_spacing = options.get_float(IrrCacheGIParameter::PARAM_MAX_SPACING, self.max_spacing).max(0.001);

        UI::print_info(Module::LIGHT, format!("Irradiance cache settings:"));
        if self.tolerance <= 0.0 {
            UI::print_info(Module::LIGHT, format!("  * Tolerance: off"));
        } else {
            UI::print_info(Module::LIGHT, format!("  * Tolerance: {:.3}", self.tolerance));
        }
        UI::print_info(Module::LIGHT, format!("  * Samples: {}", self.samples));
        UI::print_info(Module::LIGHT, format!("  * Spacing: {:.3} to {:.3}", self.min_spacing, self.max_spacing));

        let bounds = scene.get_bounds();
        let center = bounds.as_ref().map(|b| b.center()).unwrap_or_default();
        let ext = bounds
            .as_ref()
            .map(|b| b.extents())
            .unwrap_or_else(Vector3::default);
        let side = 1.0001 * MathUtils::max_f(ext.x, ext.y, ext.z).max(1.0);
        *self.root.write().unwrap() = Node::new(center, side);

        let global_name = options.get_string(IrrCacheGIParameter::PARAM_GLOBAL, None);
        self.global_photon_map = global_name
            .and_then(|name| PluginRegistry::global_photon_map_plugins().lock().unwrap().create_object(&name));
        if let Some(map) = self.global_photon_map.as_mut() {
            if !scene.calculate_photons(map.as_mut(), "global", 0, options) {
                return false;
            }
        }
        true
    }

    fn get_global_radiance(&self, state: &ShadingState) -> Color {
        if let Some(map) = self.global_photon_map.as_ref() {
            if let (Some(p), Some(n)) = (state.point(), state.normal()) {
                return map.get_radiance(p, n);
            }
        }
        if let Some(shader) = state.shader() {
            let mut tmp = state.clone();
            shader.get_radiance(&mut tmp)
        } else {
            Color::BLACK
        }
    }

    fn get_irradiance(&self, state: &ShadingState, _diffuse_reflectance: &Color) -> Color {
        if self.samples <= 0 {
            return Color::BLACK;
        }
        if state.diffuse_depth() > 0 {
            let xi = state.get_random(0, 0, 1) as f32;
            let xj = state.get_random(0, 1, 1) as f32;
            let phi = xi * 2.0 * std::f32::consts::PI;
            let cos_phi = phi.cos();
            let sin_phi = phi.sin();
            let sin_theta = xj.sqrt();
            let cos_theta = (1.0 - xj).sqrt();
            let mut w = Vector3::default();
            w.x = cos_phi * sin_theta;
            w.y = sin_phi * sin_theta;
            w.z = cos_theta;
            if let Some(onb) = state.basis() {
                let dir = onb.transform(&w);
                let ray = Ray::from_point_dir(match state.point() { Some(p) => p, None => return Color::BLACK }, &dir);
                if let Some(temp) = state.trace_final_gather(ray, 0) {
                    let mut c = self.get_global_radiance(&temp);
                    c.scale(std::f32::consts::PI);
                    return c;
                }
            }
            return Color::BLACK;
        }

        let Some(p) = state.point() else { return Color::BLACK; };
        let Some(n) = state.normal() else { return Color::BLACK; };
        if self.tolerance > 0.0 {
            if let Some(irr) = self.root.read().unwrap().lookup(p, n, self.tolerance, self.max_spacing, self.min_spacing) {
                return irr;
            }
        }

        let Some(onb) = state.basis() else { return Color::BLACK; };
        let mut irr = Color::BLACK;
        let mut inv_r = 0.0f32;
        let mut min_r = f32::INFINITY;
        let mut w = Vector3::default();
        for i in 0..self.samples {
            let xi = state.get_random(i, 0, self.samples) as f32;
            let xj = state.get_random(i, 1, self.samples) as f32;
            let phi = xi * 2.0 * std::f32::consts::PI;
            let cos_phi = phi.cos();
            let sin_phi = phi.sin();
            let sin_theta = xj.sqrt();
            let cos_theta = (1.0 - xj).sqrt();
            w.x = cos_phi * sin_theta;
            w.y = sin_phi * sin_theta;
            w.z = cos_theta;
            let dir = onb.transform(&w);
            let ray = Ray::from_point_dir(p, &dir);
            if let Some(mut temp) = state.trace_final_gather(ray, i) {
                let inst_ptr = temp.instance_ptr();
                if !inst_ptr.is_null() {
                    // Safety: pointer originates from the scene's owned instance list.
                    unsafe { (&*inst_ptr).prepare_shading_state(&mut temp) };
                }
                min_r = min_r.min(temp.ray().map(|r| r.get_max()).unwrap_or(f32::INFINITY));
                if let Some(dist) = temp.ray().map(|r| r.get_max()) {
                    inv_r += 1.0 / dist.max(1e-6);
                }
                irr.add(&self.get_global_radiance(&temp));
            }
        }
        irr.scale(std::f32::consts::PI / self.samples as f32);
        let inv_r = if inv_r != 0.0 { self.samples as f32 / inv_r } else { min_r };

        if self.tolerance > 0.0 {
            let mut guard = self.root.write().unwrap();
            guard.insert(p, n, inv_r, &irr, self.tolerance, self.inv_tolerance, self.min_spacing, self.max_spacing);
        }
        irr
    }
}

#[derive(Clone)]
struct Sample {
    pix: f32,
    piy: f32,
    piz: f32,
    nix: f32,
    niy: f32,
    niz: f32,
    inv_r0: f32,
    irr: Color,
    next: Option<Box<Sample>>,
}

impl Sample {
    fn new_query(p: &Point3, n: &Vector3) -> Self {
        let mut ni = *n;
        ni.normalize();
        Self {
            pix: p.x,
            piy: p.y,
            piz: p.z,
            nix: ni.x,
            niy: ni.y,
            niz: ni.z,
            inv_r0: 0.0,
            irr: Color::BLACK,
            next: None,
        }
    }

    fn new_sample(p: &Point3, n: &Vector3, r0: f32, irr: &Color) -> Self {
        let mut ni = *n;
        ni.normalize();
        Self {
            pix: p.x,
            piy: p.y,
            piz: p.z,
            nix: ni.x,
            niy: ni.y,
            niz: ni.z,
            inv_r0: 1.0 / r0,
            irr: *irr,
            next: None,
        }
    }
}

struct Node {
    children: [Option<Box<Node>>; 8],
    first: Option<Box<Sample>>,
    center: Point3,
    side_length: f32,
    half_side_length: f32,
    quad_side_length: f32,
}

impl Node {
    fn new(center: Point3, side_length: f32) -> Self {
        Self {
            children: Default::default(),
            first: None,
            center,
            side_length,
            half_side_length: 0.5 * side_length,
            quad_side_length: 0.25 * side_length,
        }
    }

    fn is_inside(&self, p: &Point3) -> bool {
        (p.x - self.center.x).abs() < self.half_side_length
            && (p.y - self.center.y).abs() < self.half_side_length
            && (p.z - self.center.z).abs() < self.half_side_length
    }

    fn insert(&mut self, p: &Point3, n: &Vector3, r0: f32, irr: &Color, tolerance: f32, inv_tolerance: f32, min_spacing: f32, max_spacing: f32) {
        if tolerance <= 0.0 {
            return;
        }
        let mut node = self as *mut Node;
        let r0 = MathUtils::clamp_f(r0 * tolerance, min_spacing, max_spacing) * inv_tolerance;
        unsafe {
            if (*node).is_inside(p) {
                while (*node).side_length >= (4.0 * r0 * tolerance) {
                    let mut k = 0usize;
                    if p.x > (*node).center.x { k |= 1; }
                    if p.y > (*node).center.y { k |= 2; }
                    if p.z > (*node).center.z { k |= 4; }
                    if (*node).children[k].is_none() {
                        let mut c = (*node).center;
                        if (k & 1) == 0 { c.x -= (*node).quad_side_length; } else { c.x += (*node).quad_side_length; }
                        if (k & 2) == 0 { c.y -= (*node).quad_side_length; } else { c.y += (*node).quad_side_length; }
                        if (k & 4) == 0 { c.z -= (*node).quad_side_length; } else { c.z += (*node).quad_side_length; }
                        (*node).children[k] = Some(Box::new(Node::new(c, (*node).half_side_length)));
                    }
                    let next = (*node).children[k].as_mut().map(|b| &mut **b).unwrap();
                    node = next as *mut Node;
                }
            }
            let mut s = Box::new(Sample::new_sample(p, n, r0, irr));
            s.next = (*node).first.take();
            (*node).first = Some(s);
        }
    }

    fn lookup(&self, p: &Point3, n: &Vector3, tolerance: f32, max_spacing: f32, min_spacing: f32) -> Option<Color> {
        let mut query = Sample::new_query(p, n);
        let weight = self.find(&mut query, tolerance, max_spacing, min_spacing);
        if weight > 0.0 {
            query.irr.scale(1.0 / weight);
            Some(query.irr)
        } else {
            None
        }
    }

    fn find(&self, x: &mut Sample, tolerance: f32, max_spacing: f32, min_spacing: f32) -> f32 {
        let mut weight = 0.0f32;
        let mut s_opt = self.first.as_ref();
        while let Some(s) = s_opt {
            let c2 = 1.0 - (x.nix * s.nix + x.niy * s.niy + x.niz * s.niz);
            let dx = x.pix - s.pix;
            let dy = x.piy - s.piy;
            let dz = x.piz - s.piz;
            let d2 = dx * dx + dy * dy + dz * dz;
            if c2 <= tolerance * tolerance && d2 <= max_spacing * max_spacing {
                let inv_wi = (d2.sqrt() * s.inv_r0 + c2.max(0.0).sqrt()).max(0.0);
                if inv_wi < tolerance || d2 < min_spacing * min_spacing {
                    let wi = inv_wi.recip().min(1.0e10);
                    query_accumulate(&mut x.irr, wi, &s.irr);
                    weight += wi;
                }
            }
            s_opt = s.next.as_ref();
        }
        for child in &self.children {
            if let Some(c) = child.as_ref() {
                if (c.center.x - x.pix).abs() <= self.half_side_length
                    && (c.center.y - x.piy).abs() <= self.half_side_length
                    && (c.center.z - x.piz).abs() <= self.half_side_length
                {
                    weight += c.find(x, tolerance, max_spacing, min_spacing);
                }
            }
        }
        weight
    }
}

fn query_accumulate(dest: &mut Color, wi: f32, irr: &Color) {
    if dest.is_black() {
        *dest = *irr;
        dest.scale(wi);
    } else {
        dest.madd(wi, irr);
    }
}
