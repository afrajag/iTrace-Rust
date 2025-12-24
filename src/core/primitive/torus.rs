use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Solvers, Vector3};
use crate::ITraceAPI;

/// Torus primitive defined by inner and outer radii.
#[derive(Clone)]
pub struct Torus {
    ri: f32,
    ro: f32,
    ri2: f32,
    ro2: f32,
}

impl Default for Torus {
    fn default() -> Self {
        let mut t = Self { ri: 0.25, ro: 1.0, ri2: 0.0, ro2: 0.0 };
        t.ri2 = t.ri * t.ri;
        t.ro2 = t.ro * t.ro;
        t
    }
}

impl RenderObject for Torus {
    fn update(&mut self, pl: &mut crate::core::parameter_list::ParameterList, _api: &mut ITraceAPI) -> bool {
        self.ri = pl.get_float("radiusInner", self.ri);
        self.ro = pl.get_float("radiusOuter", self.ro);
        self.ri2 = self.ri * self.ri;
        self.ro2 = self.ro * self.ro;
        true
    }
}

impl PrimitiveList for Torus {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let mut bounds = BoundingBox::from_components(-self.ro - self.ri, -self.ro - self.ri, -self.ri);
        bounds.include_components(self.ro + self.ri, self.ro + self.ri, self.ri);
        if let Some(m) = o2w { bounds = m.transform_bbox(&bounds); }
        Some(bounds)
    }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, i: i32) -> f32 {
        match i {
            0 | 2 => -self.ro - self.ri,
            1 | 3 => self.ro + self.ri,
            4 => -self.ri,
            5 => self.ri,
            _ => 0.0,
        }
    }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        let rd2x = ray.dx * ray.dx;
        let rd2y = ray.dy * ray.dy;
        let rd2z = ray.dz * ray.dz;
        let ro2x = ray.ox * ray.ox;
        let ro2y = ray.oy * ray.oy;
        let ro2z = ray.oz * ray.oz;

        let alpha = (rd2x + rd2y + rd2z) as f64;
        let beta = 2.0 * (ray.ox * ray.dx + ray.oy * ray.dy + ray.oz * ray.dz) as f64;
        let gamma = (ro2x + ro2y + ro2z - self.ri2 - self.ro2) as f64;

        let a = alpha * alpha;
        let b = 2.0 * alpha * beta;
        let c = beta * beta + 2.0 * alpha * gamma + 4.0 * self.ro2 as f64 * rd2z as f64;
        let d = 2.0 * beta * gamma + 8.0 * self.ro2 as f64 * ray.oz as f64 * ray.dz as f64;
        let e = gamma * gamma + 4.0 * self.ro2 as f64 * ro2z as f64 - 4.0 * self.ro2 as f64 * self.ri2 as f64;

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
        let p = state.transform_world_to_object(state.point().unwrap());
        let deriv = p.x * p.x + p.y * p.y + p.z * p.z - self.ri2 - self.ro2;
        let mut n = Vector3::new(p.x * deriv, p.y * deriv, p.z * deriv + 2.0 * self.ro2 * p.z);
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
