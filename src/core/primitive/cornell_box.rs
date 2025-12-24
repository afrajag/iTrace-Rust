use std::sync::Arc;

use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{IntersectionState, LightSample, LightSource, PrimitiveList, RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::ITraceAPI;

/// Cornell box primitive acting as both geometry and area light.
#[derive(Clone)]
pub struct CornellBox {
    min: Point3,
    max: Point3,
    left: Color,
    right: Color,
    top: Color,
    bottom: Color,
    back: Color,
    radiance: Color,
    samples: i32,
    lxmin: f32,
    lxmax: f32,
    lymin: f32,
    lymax: f32,
    area: f32,
    bounds: BoundingBox,
}

impl Default for CornellBox {
    fn default() -> Self {
        let mut b = Self {
            min: Point3::new(-1.0, -1.0, -1.0),
            max: Point3::new(1.0, 1.0, 1.0),
            left: Color::new(0.80, 0.25, 0.25),
            right: Color::new(0.25, 0.25, 0.80),
            top: Color::new(0.70, 0.70, 0.70),
            bottom: Color::new(0.70, 0.70, 0.70),
            back: Color::new(0.70, 0.70, 0.70),
            radiance: Color::WHITE,
            samples: 16,
            lxmin: 0.0,
            lxmax: 0.0,
            lymin: 0.0,
            lymax: 0.0,
            area: 0.0,
            bounds: BoundingBox::from_point(&Point3::new(-1.0, -1.0, -1.0)),
        };
        b.update_geometry(b.min, b.max);
        b
    }
}

impl CornellBox {
    fn update_geometry(&mut self, c0: Point3, c1: Point3) {
        self.bounds = BoundingBox::from_point(&c0);
        self.bounds.include_point(&c1);
        self.bounds.enlarge_ulps();

        self.min = *self.bounds.minimum();
        self.max = *self.bounds.maximum();

        self.lxmin = self.max.x / 3.0 + 2.0 * self.min.x / 3.0;
        self.lxmax = self.min.x / 3.0 + 2.0 * self.max.x / 3.0;
        self.lymin = self.max.y / 3.0 + 2.0 * self.min.y / 3.0;
        self.lymax = self.min.y / 3.0 + 2.0 * self.max.y / 3.0;
        self.area = (self.lxmax - self.lxmin) * (self.lymax - self.lymin);
    }

    fn color_param(pl: &mut ParameterList, key: &str, fallback: Color) -> Color {
        let mut c = pl.get_color(key, fallback);
        // Also accept legacy aliases without "Color" suffix.
        let alt = key.strip_suffix("Color").unwrap_or(key);
        c = pl.get_color(alt, c);
        c
    }
}

impl RenderObject for CornellBox {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        if let Some(c0) = pl.get_point_opt("corner0") {
            if let Some(c1) = pl.get_point_opt("corner1") {
                self.update_geometry(c0, c1);
            }
        }
        // Accept alternative names matching Java parameter constants.
        if let Some(c0) = pl.get_point_opt("min") {
            if let Some(c1) = pl.get_point_opt("max") {
                self.update_geometry(c0, c1);
            }
        }

        self.left = Self::color_param(pl, "leftColor", self.left);
        self.right = Self::color_param(pl, "rightColor", self.right);
        self.top = Self::color_param(pl, "topColor", self.top);
        self.bottom = Self::color_param(pl, "bottomColor", self.bottom);
        self.back = Self::color_param(pl, "backColor", self.back);

        // Scene files often use shorter names.
        self.left = pl.get_color("left", self.left);
        self.right = pl.get_color("right", self.right);
        self.top = pl.get_color("top", self.top);
        self.bottom = pl.get_color("bottom", self.bottom);
        self.back = pl.get_color("back", self.back);

        // Radiance aliases: radiance/emit.
        let mut rad = pl.get_color("radiance", self.radiance);
        rad = pl.get_color("emit", rad);
        self.radiance = rad;
        self.samples = pl.get_int("samples", self.samples).max(1);
        true
    }
}

impl PrimitiveList for CornellBox {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        match o2w {
            Some(m) => Some(m.transform_bbox(&self.bounds)),
            None => Some(self.bounds.clone()),
        }
    }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, i: i32) -> f32 {
        match i {
            0 => self.min.x,
            1 => self.max.x,
            2 => self.min.y,
            3 => self.max.y,
            4 => self.min.z,
            5 => self.max.z,
            _ => 0.0,
        }
    }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        let mut interval_min = ray.min();
        let mut interval_max = ray.max();
        let org_x = ray.ox;
        let org_y = ray.oy;
        let org_z = ray.oz;
        let inv_dir_x = 1.0 / ray.dx;
        let inv_dir_y = 1.0 / ray.dy;
        let inv_dir_z = 1.0 / ray.dz;
        let mut t1;
        let mut t2;
        let mut side_in = -1;
        let mut side_out = -1;

        t1 = (self.min.x - org_x) * inv_dir_x;
        t2 = (self.max.x - org_x) * inv_dir_x;
        if inv_dir_x > 0.0 {
            if t1 > interval_min { interval_min = t1; side_in = 0; }
            if t2 < interval_max { interval_max = t2; side_out = 1; }
        } else {
            if t2 > interval_min { interval_min = t2; side_in = 1; }
            if t1 < interval_max { interval_max = t1; side_out = 0; }
        }
        if interval_min > interval_max { return; }

        t1 = (self.min.y - org_y) * inv_dir_y;
        t2 = (self.max.y - org_y) * inv_dir_y;
        if inv_dir_y > 0.0 {
            if t1 > interval_min { interval_min = t1; side_in = 2; }
            if t2 < interval_max { interval_max = t2; side_out = 3; }
        } else {
            if t2 > interval_min { interval_min = t2; side_in = 3; }
            if t1 < interval_max { interval_max = t1; side_out = 2; }
        }
        if interval_min > interval_max { return; }

        t1 = (self.min.z - org_z) * inv_dir_z;
        t2 = (self.max.z - org_z) * inv_dir_z;
        if inv_dir_z > 0.0 {
            if t1 > interval_min { interval_min = t1; side_in = 4; }
            if t2 < interval_max { interval_max = t2; side_out = 5; }
        } else {
            if t2 > interval_min { interval_min = t2; side_in = 5; }
            if t1 < interval_max { interval_max = t1; side_out = 4; }
        }
        if interval_min > interval_max { return; }

        if side_in != 2 && ray.is_inside(interval_min) {
            ray.set_max(interval_min);
            state.set_intersection(side_in);
        } else if side_out != 2 && ray.is_inside(interval_max) {
            ray.set_max(interval_max);
            state.set_intersection(side_out);
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        if let Some(ray) = state.ray().cloned() {
            let mut p = Point3::default();
            ray.point_into(&mut p);
            state.set_point(p);
        }
        let prim = state.primitive_id();
        let mut n = match prim {
            0 => Vector3::new(1.0, 0.0, 0.0),
            1 => Vector3::new(-1.0, 0.0, 0.0),
            2 => Vector3::new(0.0, 1.0, 0.0),
            3 => Vector3::new(0.0, -1.0, 0.0),
            4 => Vector3::new(0.0, 0.0, 1.0),
            5 => Vector3::new(0.0, 0.0, -1.0),
            _ => Vector3::default(),
        };
        let inst_ptr = state.instance_ptr();
        if inst_ptr.is_null() {
            return;
        }
        // Safety: pointer originates from the scene's owned instance list.
        let inst = unsafe { &*inst_ptr };
        let time = state.time();
        n = inst.world_to_object(time).transform_transpose_v(&n);
        n.normalize();
        state.set_normal(n);
        state.set_geo_normal(n);
        if let Some(shader) = inst.get_shader(0) { state.set_shader(Some(shader)); }
        if let Some(modifier) = inst.get_modifier(0) { state.set_modifier(Some(modifier)); }
        state.set_basis(OrthoNormalBasis::make_from_w(state.normal().unwrap()));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}

impl Shader for CornellBox {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let side = state.primitive_id();
        let kd = match side {
            0 => self.left,
            1 => self.right,
            3 => self.back,
            4 => self.bottom,
            5 => {
                if let Some(p) = state.point() {
                    if let Some(ray) = state.ray() {
                        if p.x >= self.lxmin && p.x < self.lxmax && p.y >= self.lymin && p.y < self.lymax && ray.dz > 0.0 {
                            return if state.include_lights() { self.radiance } else { Color::BLACK };
                        }
                    }
                }
                self.top
            }
            _ => Color::BLACK,
        };
        state.faceforward();
        state.init_light_samples();
        state.init_caustic_samples();
        state.diffuse(kd)
    }

    fn scatter_photon(&self, state: &mut ShadingState, power: &Color) {
        let side = state.primitive_id();
        let kd = match side {
            0 => self.left,
            1 => self.right,
            3 => self.back,
            4 => self.bottom,
            5 => {
                if let Some(p) = state.point() {
                    if let Some(ray) = state.ray() {
                        if p.x >= self.lxmin && p.x < self.lxmax && p.y >= self.lymin && p.y < self.lymax && ray.dz > 0.0 {
                            return;
                        }
                    }
                }
                self.top
            }
            _ => Color::BLACK,
        };
        if let (Some(n), Some(ray)) = (state.normal().cloned(), state.ray().cloned()) {
            if Vector3::dot(&n, &ray.direction()) > 0.0 {
                let mut nflip = n;
                nflip.negate();
                state.set_normal(nflip);
                if let Some(g) = state.geo_normal().cloned() {
                    let mut gflip = g;
                    gflip.negate();
                    state.set_geo_normal(gflip);
                }
            }
        }
        state.store_photon(&state.ray().unwrap().direction(), power, kd);
        let avg = kd.average();
        let rnd = state.get_random(0, 0, 1);
        if rnd < avg as f64 {
            let mut power = *power;
            power.mul(&kd);
            power.scale(1.0 / avg);
            let onb = OrthoNormalBasis::make_from_w(state.normal().unwrap());
            let u = (2.0 * std::f64::consts::PI * rnd / avg as f64) as f32;
            let v = state.get_random(0, 1, 1) as f32;
            let s = v.sqrt();
            let s1 = (1.0 - v).sqrt();
            let w = Vector3::new(u.cos() * s, u.sin() * s, s1);
            let mut w_world = Vector3::default();
            onb.transform_into(&w, &mut w_world);
            if let Some(p) = state.point().cloned() {
                state.trace_diffuse_photon(Ray::from_point_dir(&p, &w_world), &power);
            }
        }
    }
}

impl LightSource for CornellBox {
    fn get_num_samples(&self) -> i32 { self.samples }

    fn get_samples(&self, state: &mut ShadingState) {
        let Some(p) = state.point().cloned() else { return; };
        if self.bounds.contains_point(&p) && p.z < self.max.z {
            let n = if state.diffuse_depth() > 0 { 1 } else { self.samples };
            let a = self.area / n as f32;
            for i in 0..n {
                let rx = state.get_random(i, 0, n) as f32;
                let ry = state.get_random(i, 1, n) as f32;
                let lp = Point3::new(
                    self.lxmin * (1.0 - rx) + self.lxmax * rx,
                    self.lymin * (1.0 - ry) + self.lymax * ry,
                    self.max.z - 0.001,
                );
                let mut sample = LightSample::new();
                sample.set_shadow_ray(Ray::from_points(&p, &lp));
                let cos_nx = if let Some(n) = state.normal() { sample.dot(n) } else { 0.0 };
                if cos_nx <= 0.0 {
                    continue;
                }
                if let Some(shadow) = sample.shadow_ray().cloned() {
                    let cos_ny = shadow.dz;
                    if cos_ny > 0.0 {
                        let r = shadow.max();
                        let g = cos_ny / (r * r);
                        let scale = g * a;
                        let mut rd = self.radiance;
                        rd.scale(scale);
                        sample.set_radiance(rd, rd);
                        let mut s = sample.clone();
                        s.trace_shadow(state);
                        state.add_sample(s);
                    } else {
                    }
                }
            }
        }
    }

    fn get_photon(&self, rand_x1: f64, rand_y1: f64, rand_x2: f64, rand_y2: f64, p: &mut Point3, dir: &mut Vector3, power: &mut Color) {
        p.x = self.lxmin * (1.0 - rand_x2 as f32) + self.lxmax * rand_x2 as f32;
        p.y = self.lymin * (1.0 - rand_y2 as f32) + self.lymax * rand_y2 as f32;
        p.z = self.max.z - 0.001;
        let u = 2.0 * std::f64::consts::PI * rand_x1;
        let s = rand_y1.sqrt();
        dir.x = (u.cos() * s) as f32;
        dir.y = (u.sin() * s) as f32;
        dir.z = -(1.0 - rand_y1).sqrt() as f32;
        *power = self.radiance;
        power.scale(std::f32::consts::PI * self.area);
    }

    fn get_power(&self) -> f32 {
        let mut p = self.radiance;
        p.scale(std::f32::consts::PI * self.area);
        p.luminance()
    }

    fn create_instance(&self) -> Option<crate::core::Instance> {
        let light_arc: Arc<dyn PrimitiveList> = Arc::new(self.clone());
        let shader: Arc<dyn Shader> = Arc::new(self.clone());
        crate::core::Instance::create_temporary(light_arc, Matrix4::IDENTITY, shader).map(|inst| (*inst).clone())
    }
}
