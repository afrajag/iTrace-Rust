use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState, Tesselatable};
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::math::solvers::Solvers;
use crate::ITraceAPI;
use std::f32::consts::PI;

/// Cylinder with unit radius and height spanning z in [-1, 1].
#[derive(Clone, Default)]
pub struct CylinderShape;

impl RenderObject for CylinderShape {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl Tesselatable for CylinderShape {
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>> { Some(Box::new(self.clone())) }
    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> { PrimitiveList::get_world_bounds(self, o2w) }
}

impl PrimitiveList for CylinderShape {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let bounds = BoundingBox::from_size(1.0);
        Some(match o2w { Some(m) => m.transform_bbox(&bounds), None => bounds })
    }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, i: i32) -> f32 { if (i & 1) == 0 { -1.0 } else { 1.0 } }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        let qa = (ray.dx * ray.dx + ray.dy * ray.dy) as f64;
        let qb = 2.0 * ((ray.dx * ray.ox + ray.dy * ray.oy) as f64);
        let qc = ((ray.ox * ray.ox + ray.oy * ray.oy) - 1.0) as f64;
        if let Some(t) = Solvers::solve_quadric(qa, qb, qc) {
            if t[0] >= ray.get_max() as f64 || t[1] <= ray.get_min() as f64 {
                return;
            }

            let mut t_hit = None;
            let mut uv = None;

            if t[0] > ray.get_min() as f64 {
                let thit = t[0] as f32;
                let z = ray.oz + thit * ray.dz;
                if (-1.0..=1.0).contains(&z) {
                    let px = ray.ox + thit * ray.dx;
                    let py = ray.oy + thit * ray.dy;
                    let mut n = Vector3::new(px, py, 0.0);
                    n.normalize();
                    let mut phi = n.y.atan2(n.x);
                    if phi < 0.0 { phi += 2.0 * PI; }
                    t_hit = Some(thit);
                    uv = Some((phi / (2.0 * PI), (z + 1.0) * 0.5));
                }
            }

            if t_hit.is_none() && t[1] < ray.get_max() as f64 {
                let thit = t[1] as f32;
                let z = ray.oz + thit * ray.dz;
                if (-1.0..=1.0).contains(&z) {
                    let px = ray.ox + thit * ray.dx;
                    let py = ray.oy + thit * ray.dy;
                    let mut n = Vector3::new(px, py, 0.0);
                    n.normalize();
                    let mut phi = n.y.atan2(n.x);
                    if phi < 0.0 { phi += 2.0 * PI; }
                    t_hit = Some(thit);
                    uv = Some((phi / (2.0 * PI), (z + 1.0) * 0.5));
                }
            }

            if let (Some(thit), Some((u, v))) = (t_hit, uv) {
                ray.set_max(thit);
                state.set_intersection_uv(0, u, v);
            }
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

        let obj_p = inst.world_to_object(time).transform_p(&p);
        let mut n = Vector3::new(obj_p.x, obj_p.y, 0.0);
        n.normalize();

        let mut world_n = inst.world_to_object(time).transform_transpose_v(&n);
        world_n.normalize();
        let v = inst.object_to_world(time).transform_v(&Vector3::new(0.0, 0.0, 1.0));

        state.set_normal(world_n);
        state.set_geo_normal(world_n);
        if let Some(shader) = inst.get_shader(0) { state.set_shader(Some(shader)); }
        if let Some(modifier) = inst.get_modifier(0) { state.set_modifier(Some(modifier)); }
        state.set_basis(OrthoNormalBasis::make_from_wv(&world_n, &v));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}
