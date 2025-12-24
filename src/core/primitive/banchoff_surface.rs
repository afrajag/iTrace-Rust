use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Solvers, Vector3};
use crate::ITraceAPI;

/// Quartic Banchoff surface primitive.
pub struct BanchoffSurface;

impl Default for BanchoffSurface {
    fn default() -> Self { Self }
}

impl RenderObject for BanchoffSurface {
    fn update(&mut self, _pl: &mut crate::core::parameter_list::ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl PrimitiveList for BanchoffSurface {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let mut bounds = BoundingBox::from_size(1.5);
        if let Some(m) = o2w { bounds = m.transform_bbox(&bounds); }
        Some(bounds)
    }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, i: i32) -> f32 {
        if (i & 1) == 0 { -1.5 } else { 1.5 }
    }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        let rd2x = ray.dx * ray.dx;
        let rd2y = ray.dy * ray.dy;
        let rd2z = ray.dz * ray.dz;
        let ro2x = ray.ox * ray.ox;
        let ro2y = ray.oy * ray.oy;
        let ro2z = ray.oz * ray.oz;

        let a = (rd2y * rd2y + rd2z * rd2z + rd2x * rd2x) as f64;
        let b = 4.0 * (ray.oy * rd2y * ray.dy + ray.oz * ray.dz * rd2z + ray.ox * ray.dx * rd2x) as f64;
        let c = (-rd2x - rd2y - rd2z + 6.0 * (ro2y * rd2y + ro2z * rd2z + ro2x * rd2x)) as f64;
        let d = 2.0
            * (2.0 * ro2z * ray.oz * ray.dz - ray.oz * ray.dz + 2.0 * ro2x * ray.ox * ray.dx + 2.0 * ro2y * ray.oy * ray.dy
                - ray.ox * ray.dx
                - ray.oy * ray.dy) as f64;
        let e = 3.0 / 8.0 + (-ro2z + ro2z * ro2z - ro2y + ro2y * ro2y - ro2x + ro2x * ro2x) as f64;
        if let Some(ts) = Solvers::solve_quartic(a, b, c, d, e) {
            if ts[0] >= ray.max() as f64 || ts[ts.len() - 1] <= ray.min() as f64 {
                return;
            }
            for t in ts {
                if t > ray.min() as f64 {
                    let t = t as f32;
                    ray.set_max(t);
                    state.set_intersection(0);
                    return;
                }
            }
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        if let Some(ray) = state.ray().cloned() {
            let mut p = Point3::default();
            ray.point_into(&mut p);
            state.set_point(p);
        }
            let parent_ptr = state.instance_ptr();
            if parent_ptr.is_null() {
                return;
            }
            // Safety: pointer originates from the scene's owned instance list.
            let parent = unsafe { &*parent_ptr };
        let local = state.transform_world_to_object(state.point().unwrap());
        let mut n = Vector3::new(
            local.x * (2.0 * local.x * local.x - 1.0),
            local.y * (2.0 * local.y * local.y - 1.0),
            local.z * (2.0 * local.z * local.z - 1.0),
        );
        n.normalize();
        state.set_shader(parent.get_shader(0));
        state.set_modifier(parent.get_modifier(0));
        let mut wn = state.transform_normal_object_to_world(&n);
        wn.normalize();
        state.set_normal(wn);
        state.set_geo_normal(wn);
        state.set_basis(OrthoNormalBasis::make_from_w(state.normal().unwrap()));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}
