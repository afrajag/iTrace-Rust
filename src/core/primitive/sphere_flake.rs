use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::system::Module;
use crate::system::UI;
use crate::ITraceAPI;
use std::sync::atomic::{AtomicU64, Ordering};
use once_cell::sync::Lazy;
use std::f32::consts::PI;

const MAX_LEVEL: i32 = 20;

#[inline]
fn java_sqrt_f32(x: f32) -> f32 {
    // Java uses Math.sqrt (double) and then casts back to float in SphereFlake.
    (x as f64).sqrt() as f32
}

#[inline]
fn java_normalize_in_place(v: &mut Vector3) {
    // Java's Vector3.normalize(): inv = 1.0f / (float)Math.sqrt(x*x+y*y+z*z)
    let len = java_sqrt_f32(v.x * v.x + v.y * v.y + v.z * v.z);
    if len > 0.0 {
        let inv = 1.0f32 / len;
        v.x *= inv;
        v.y *= inv;
        v.z *= inv;
    }
}

// Matches the Java geometric series table to avoid repeated powf calls during recursion.
static BOUNDING_RADIUS_OFFSET: Lazy<[f32; (MAX_LEVEL as usize) + 1]> = Lazy::new(|| {
    let mut offset = [0.0f32; (MAX_LEVEL as usize) + 1];
    let mut r: i32 = 3;
    for v in offset.iter_mut() {
        let rf = r as f32;
        *v = (rf - 3.0) / rf;
        // Match Java's 32-bit int overflow behavior.
        r = r.wrapping_mul(3);
    }
    offset
});

static RECURSIVE_PATTERN: Lazy<[[f32; 3]; 9]> = Lazy::new(|| {
    let mut pattern = [[0.0f32; 3]; 9];
    // Java computes angles/trig in double and then casts to float.
    // Do the same here to avoid small geometry drift that compounds with recursion.
    let mut a: f64 = 0.0;
    let da_lower: f64 = 2.0 * std::f64::consts::PI / 6.0;
    let da_upper: f64 = 2.0 * std::f64::consts::PI / 3.0;
    for i in 0..6 {
        pattern[i][0] = -0.3;
        pattern[i][1] = a.sin() as f32;
        pattern[i][2] = a.cos() as f32;
        a += da_lower;
    }
    a -= da_lower * 0.5;
    for i in 6..9 {
        pattern[i][0] = 0.7;
        pattern[i][1] = a.sin() as f32;
        pattern[i][2] = a.cos() as f32;
        a += da_upper;
    }
    for p in pattern.iter_mut() {
        // Java: float n = 1 / (float) Math.sqrt(x*x+y*y+z*z);
        let x = p[0] as f64;
        let y = p[1] as f64;
        let z = p[2] as f64;
        let len_f = (x * x + y * y + z * z).sqrt() as f32;
        if len_f > 0.0 {
            let inv = 1.0f32 / len_f;
            p[0] *= inv;
            p[1] *= inv;
            p[2] *= inv;
        }
    }
    pattern
});

fn bounding_radius_factor(level: i32) -> f32 {
    if level <= 0 {
        1.0
    } else {
        let idx = level.min(MAX_LEVEL) as usize;
        1.0 + BOUNDING_RADIUS_OFFSET[idx]
    }
}

/// Recursive sphereflake primitive.
pub struct SphereFlake {
    level: i32,
    axis: Vector3,
    base_radius: f32,
}

// Global counters to diagnose traversal cost across buckets.
pub static VISIT_ACC: AtomicU64 = AtomicU64::new(0);
pub static VISIT_RAYS: AtomicU64 = AtomicU64::new(0);

impl Default for SphereFlake {
    fn default() -> Self {
        Self { level: 2, axis: Vector3::new(0.0, 0.0, 1.0), base_radius: 1.0 }
    }
}

impl RenderObject for SphereFlake {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.level = pl.get_int("level", self.level).clamp(0, MAX_LEVEL);
        self.axis = pl.get_vector("axis", self.axis);
        java_normalize_in_place(&mut self.axis);
        self.base_radius = pl.get_float("radius", self.base_radius).abs();
        true
    }
}

impl PrimitiveList for SphereFlake {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let r = self.base_radius * bounding_radius_factor(self.level);
        let bounds = BoundingBox::from_size(r);
        Some(match o2w { Some(m) => m.transform_bbox(&bounds), None => bounds })
    }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, i: i32) -> f32 {
        let r = self.base_radius * bounding_radius_factor(self.level);
        if (i & 1) == 0 { -r } else { r }
    }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        let qa = ray.dx * ray.dx + ray.dy * ray.dy + ray.dz * ray.dz;
        if !qa.is_finite() || qa == 0.0 {
            return;
        }
        let qa_inv = 1.0 / qa;
        let mut visits: u64 = 0;
        self.intersect_flake(ray, state, self.level, qa, qa_inv, 0.0, 0.0, 0.0, self.axis.x, self.axis.y, self.axis.z, self.base_radius, &mut visits);
        VISIT_ACC.fetch_add(visits, Ordering::Relaxed);
        VISIT_RAYS.fetch_add(1, Ordering::Relaxed);
        if visits > 1_000_000 {
            UI::print_warning(Module::GEOM, format!("Sphereflake ray visited {} nodes (level={})", visits, self.level));
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        let Some(ray) = state.ray().cloned() else { return; };
        let inst_ptr = state.instance_ptr();
        if inst_ptr.is_null() {
            return;
        }
        // Safety: pointer originates from the scene's owned instance list.
        let inst = unsafe { &*inst_ptr };
        let time = state.time();

        let mut p = Point3::default();
        ray.point_into(&mut p);
        state.set_point(p);

        let local_p = state.transform_world_to_object(&p);
        let cx = state.u();
        let cy = state.v();
        let cz = state.w();
        let mut n = Vector3::new(local_p.x - cx, local_p.y - cy, local_p.z - cz);
        n.normalize();

        let mut world_n = inst.world_to_object(time).transform_transpose_v(&n);
        world_n.normalize();
        let mut v = Vector3::new(-2.0 * PI * n.y, 2.0 * PI * n.x, 0.0);
        v = inst.object_to_world(time).transform_v(&v);

        if let Some(shader) = inst.get_shader(0) { state.set_shader(Some(shader)); }
        if let Some(modifier) = inst.get_modifier(0) { state.set_modifier(Some(modifier)); }

        state.set_normal(world_n);
        state.set_geo_normal(world_n);
        state.set_basis(OrthoNormalBasis::make_from_wv(&world_n, &v));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}

impl SphereFlake {
    #[allow(clippy::too_many_arguments)]
    fn intersect_flake(
        &self,
        ray: &mut Ray,
        state: &mut IntersectionState,
        level: i32,
        qa: f32,
        qa_inv: f32,
        cx: f32,
        cy: f32,
        cz: f32,
        dx: f32,
        dy: f32,
        dz: f32,
        radius: f32,
        visits: &mut u64,
    ) {
        *visits += 1;
        if !qa.is_finite() || !qa_inv.is_finite() || !cx.is_finite() || !cy.is_finite() || !cz.is_finite() || !dx.is_finite() || !dy.is_finite() || !dz.is_finite() || !radius.is_finite() {
            return;
        }
        if level <= 0 {
            let vcx = cx - ray.ox;
            let vcy = cy - ray.oy;
            let vcz = cz - ray.oz;
            let mut b = ray.dx * vcx;
            b += ray.dy * vcy;
            b += ray.dz * vcz;
            let mut vcd = vcx * vcx;
            vcd += vcy * vcy;
            vcd += vcz * vcz;
            let disc = (b * b) - qa * (vcd - radius * radius);
            if disc.is_finite() && disc > 0.0 {
                let d = java_sqrt_f32(disc);
                let t1 = (b - d) * qa_inv;
                let t2 = (b + d) * qa_inv;
                if t1 < ray.get_max() && t2 > ray.get_min() {
                    if t1 > ray.get_min() {
                        ray.set_max(t1);
                    } else {
                        ray.set_max(t2);
                    }
                    state.set_intersection_uvw(0, cx, cy, cz);
                    if crate::core::probe::trace_probe_active() {
                        UI::print_info(
                            Module::GEOM,
                            format!(
                                "PROBE sf-hit level={} disc={:.9} t={:.9} c=({:.9},{:.9},{:.9}) r={:.9}",
                                level,
                                disc,
                                ray.get_max(),
                                cx,
                                cy,
                                cz,
                                radius
                            ),
                        );
                    }
                }
            }
            return;
        }

        let bound_radius = radius * bounding_radius_factor(level);
        let vcx = cx - ray.ox;
        let vcy = cy - ray.oy;
        let vcz = cz - ray.oz;
        let mut b = ray.dx * vcx;
        b += ray.dy * vcy;
        b += ray.dz * vcz;
        let mut vcd = vcx * vcx;
        vcd += vcy * vcy;
        vcd += vcz * vcz;
        let mut disc = (b * b) - qa * (vcd - bound_radius * bound_radius);
        if !disc.is_finite() || disc <= 0.0 {
            return;
        }

        let mut d = java_sqrt_f32(disc);
        let mut t1 = (b - d) * qa_inv;
        let mut t2 = (b + d) * qa_inv;
        if t1 >= ray.get_max() || t2 <= ray.get_min() {
            return;
        }

        disc = (b * b) - qa * (vcd - radius * radius);
        if disc.is_finite() && disc > 0.0 {
            d = java_sqrt_f32(disc);
            t1 = (b - d) * qa_inv;
            t2 = (b + d) * qa_inv;
            if t1 < ray.get_max() && t2 > ray.get_min() {
                if t1 > ray.get_min() {
                    ray.set_max(t1);
                } else {
                    ray.set_max(t2);
                }
                state.set_intersection_uvw(0, cx, cy, cz);
                    if crate::core::probe::trace_probe_active() {
                        UI::print_info(
                            Module::GEOM,
                            format!(
                            "PROBE sf-hit level={} disc={:.9} t={:.9} c=({:.9},{:.9},{:.9}) r={:.9}",
                                level,
                            disc,
                                ray.get_max(),
                                cx,
                                cy,
                                cz,
                                radius
                            ),
                        );
                    }
            }
        }

        let mut b1x;
        let mut b1y;
        let mut b1z;
        if dx * dx < dy * dy && dx * dx < dz * dz {
            b1x = 0.0;
            b1y = dz;
            b1z = -dy;
        } else if dy * dy < dz * dz {
            b1x = dz;
            b1y = 0.0;
            b1z = -dx;
        } else {
            b1x = dy;
            b1y = -dx;
            b1z = 0.0;
        }
        let mut n = java_sqrt_f32(b1x * b1x + b1y * b1y + b1z * b1z);
        if n == 0.0 {
            UI::print_warning(Module::GEOM, "Sphereflake basis degenerated; skipping child recursion".to_string());
            return;
        }
        n = 1.0 / n;
        b1x *= n;
        b1y *= n;
        b1z *= n;
        let b2x = dy * b1z - dz * b1y;
        let b2y = dz * b1x - dx * b1z;
        let b2z = dx * b1y - dy * b1x;
        b1x = dy * b2z - dz * b2y;
        b1y = dz * b2x - dx * b2z;
        b1z = dx * b2y - dy * b2x;

        // Java uses: radius * (1 / 3.0f)
        let nr = radius * (1.0f32 / 3.0f32);
        let scale = radius + nr;
        for p in RECURSIVE_PATTERN.iter() {
            let mut ndx = p[0] * dx;
            ndx += p[1] * b1x;
            ndx += p[2] * b2x;
            let mut ndy = p[0] * dy;
            ndy += p[1] * b1y;
            ndy += p[2] * b2y;
            let mut ndz = p[0] * dz;
            ndz += p[1] * b1z;
            ndz += p[2] * b2z;
            self.intersect_flake(
                ray,
                state,
                level - 1,
                qa,
                qa_inv,
                cx + scale * ndx,
                cy + scale * ndy,
                cz + scale * ndz,
                ndx,
                ndy,
                ndz,
                nr,
                visits,
            );
        }
    }
}
