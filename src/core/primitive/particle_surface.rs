use crate::core::{FloatParameter, IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Solvers, Vector3};
use crate::ITraceAPI;

/// Simple particle spheres primitive set.
#[derive(Clone, Default)]
pub struct ParticleSurface {
    particles: Option<FloatParameter>,
    radius: f32,
    radius2: f32,
    count: i32,
}

impl RenderObject for ParticleSurface {
    fn update(&mut self, pl: &mut crate::core::parameter_list::ParameterList, _api: &mut ITraceAPI) -> bool {
        if let Some(p) = pl.get_point_array("particles") {
            self.particles = Some(p);
        }
        self.radius = pl.get_float("radius", self.radius);
        self.radius2 = self.radius * self.radius;
        self.count = pl.get_int("num", self.count);
        if let Some(data) = self.particles.as_ref().and_then(|p| p.data.as_ref()) {
            self.count = self.count.min((data.len() as i32) / 3);
        }
        self.particles.is_some() && self.count > 0
    }
}

impl PrimitiveList for ParticleSurface {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let Some(data) = self.particles.as_ref().and_then(|p| p.data.as_ref()) else { return None; };
        let mut bounds = BoundingBox::new_empty();
        for chunk in data.chunks_exact(3).take(self.count as usize) {
            bounds.include_components(chunk[0], chunk[1], chunk[2]);
        }
        let min = bounds.minimum().clone();
        let max = bounds.maximum().clone();
        bounds.include_point(&Point3::new(min.x - self.radius, min.y - self.radius, min.z - self.radius));
        bounds.include_point(&Point3::new(max.x + self.radius, max.y + self.radius, max.z + self.radius));
        Some(match o2w { Some(m) => m.transform_bbox(&bounds), None => bounds })
    }

    fn get_num_primitives(&self) -> i32 { self.count }

    fn get_primitive_bound(&self, prim_id: i32, i: i32) -> f32 {
        let Some(data) = self.particles.as_ref().and_then(|p| p.data.as_ref()) else { return 0.0; };
        let base = prim_id as usize * 3 + (i as usize >> 1);
        if base >= data.len() { return 0.0; }
        let c = data[base];
        if (i & 1) == 0 { c - self.radius } else { c + self.radius }
    }

    fn intersect_primitive(&self, ray: &mut Ray, prim_id: i32, state: &mut IntersectionState) {
        let Some(data) = self.particles.as_ref().and_then(|p| p.data.as_ref()) else { return; };
        let i3 = prim_id as usize * 3;
        let ocx = ray.ox - data[i3];
        let ocy = ray.oy - data[i3 + 1];
        let ocz = ray.oz - data[i3 + 2];
        let qa = ray.dx * ray.dx + ray.dy * ray.dy + ray.dz * ray.dz;
        let qb = 2.0 * (ray.dx * ocx + ray.dy * ocy + ray.dz * ocz);
        let qc = ocx * ocx + ocy * ocy + ocz * ocz - self.radius2;
        if let Some(sol) = Solvers::solve_quadric(qa as f64, qb as f64, qc as f64) {
            if sol[0] >= ray.max() as f64 || sol[1] <= ray.min() as f64 {
                return;
            }
            let t = if sol[0] > ray.min() as f64 { sol[0] as f32 } else { sol[1] as f32 };
            ray.set_max(t);
            state.set_intersection(prim_id);
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        if let Some(ray) = state.ray().cloned() {
            let mut p = Point3::default();
            ray.point_into(&mut p);
            state.set_point(p);
        }
        let local = state.transform_world_to_object(state.point().unwrap());
        if let Some(data) = self.particles.as_ref().and_then(|p| p.data.as_ref()) {
            let idx = state.primitive_id() as usize * 3;
            let center = Point3::new(data[idx], data[idx + 1], data[idx + 2]);
            let mut n = Vector3::new(local.x - center.x, local.y - center.y, local.z - center.z);
            n.normalize();
            state.set_shader(state.instance().and_then(|i| i.get_shader(0)));
            state.set_modifier(state.instance().and_then(|i| i.get_modifier(0)));
            let mut wn = state.transform_normal_object_to_world(&n);
            wn.normalize();
            state.set_normal(wn);
            state.set_geo_normal(wn);
            state.set_basis(OrthoNormalBasis::make_from_w(state.normal().unwrap()));
        }
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}
