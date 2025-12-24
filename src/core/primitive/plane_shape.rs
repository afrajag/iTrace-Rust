use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState, Tesselatable};
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::ITraceAPI;

/// Infinite plane primitive mirroring the Java implementation.
#[derive(Clone)]
pub struct PlaneShape {
    center: Point3,
    normal: Vector3,
    k: i32,
    bnu: f32,
    bnv: f32,
    bnd: f32,
    cnu: f32,
    cnv: f32,
    cnd: f32,
}

impl Default for PlaneShape {
    fn default() -> Self {
        Self {
            center: Point3::new(0.0, 0.0, 0.0),
            normal: Vector3::new(0.0, 1.0, 0.0),
            k: 3,
            bnu: 0.0,
            bnv: 0.0,
            bnd: 0.0,
            cnu: 0.0,
            cnv: 0.0,
            cnd: 0.0,
        }
    }
}

impl RenderObject for PlaneShape {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.center = pl.get_point("center", self.center);

        let sentinel = Point3::new(f32::NAN, f32::NAN, f32::NAN);
        let b = pl.get_point("point1", sentinel);
        let c = pl.get_point("point2", sentinel);
        if !b.x.is_nan() && !c.x.is_nan() {
            let v0 = self.center;
            let v1 = b;
            let v2 = c;
            let mut ng = Vector3::default();
            let mut e1 = Vector3::default();
            let mut e2 = Vector3::default();
            Point3::sub(&v1, &v0, &mut e1);
            Point3::sub(&v2, &v0, &mut e2);
            Vector3::cross(&e1, &e2, &mut ng);
            ng.normalize();
            self.normal = ng;

            if ng.x.abs() > ng.y.abs() && ng.x.abs() > ng.z.abs() {
                self.k = 0;
            } else if ng.y.abs() > ng.z.abs() {
                self.k = 1;
            } else {
                self.k = 2;
            }

            let (ax, ay, bx, by, cx, cy) = match self.k {
                0 => {
                    let ax = v0.y;
                    let ay = v0.z;
                    let bx = v2.y - ax;
                    let by = v2.z - ay;
                    let cx = v1.y - ax;
                    let cy = v1.z - ay;
                    (ax, ay, bx, by, cx, cy)
                }
                1 => {
                    let ax = v0.z;
                    let ay = v0.x;
                    let bx = v2.z - ax;
                    let by = v2.x - ay;
                    let cx = v1.z - ax;
                    let cy = v1.x - ay;
                    (ax, ay, bx, by, cx, cy)
                }
                _ => {
                    let ax = v0.x;
                    let ay = v0.y;
                    let bx = v2.x - ax;
                    let by = v2.y - ay;
                    let cx = v1.x - ax;
                    let cy = v1.y - ay;
                    (ax, ay, bx, by, cx, cy)
                }
            };

            let det = bx * cy - by * cx;
            self.bnu = -by / det;
            self.bnv = bx / det;
            self.bnd = (by * ax - bx * ay) / det;
            self.cnu = cy / det;
            self.cnv = -cx / det;
            self.cnd = (cx * ay - cy * ax) / det;
        } else {
            self.normal = pl.get_vector("normal", self.normal);
            self.k = 3;
            self.bnu = 0.0;
            self.bnv = 0.0;
            self.bnd = 0.0;
            self.cnu = 0.0;
            self.cnv = 0.0;
            self.cnd = 0.0;
        }
        true
    }
}

impl Tesselatable for PlaneShape {
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>> { Some(Box::new(self.clone())) }
    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> { PrimitiveList::get_world_bounds(self, o2w) }
}

impl PrimitiveList for PlaneShape {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> { None }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, _bound_index: i32) -> f32 { 0.0 }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        let dn = self.normal.x * ray.dx + self.normal.y * ray.dy + self.normal.z * ray.dz;
        if dn == 0.0 {
            return;
        }
        let t = ((self.center.x - ray.ox) * self.normal.x + (self.center.y - ray.oy) * self.normal.y + (self.center.z - ray.oz) * self.normal.z) / dn;
        if ray.is_inside(t) {
            ray.set_max(t);
            // Match Java: Plane only stores the primitive id at intersection time.
            // UV coordinates are computed in `prepare_shading_state()` from the object-space hit point.
            state.set_intersection(0);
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

        // Match Java: compute UVs from the object-space hit point.
        let obj_p = inst.world_to_object(time).transform_p(&p);
        let (hu, hv) = match self.k {
            0 => (obj_p.y, obj_p.z),
            1 => (obj_p.z, obj_p.x),
            2 => (obj_p.x, obj_p.y),
            _ => (0.0, 0.0),
        };
        let u = hu * self.bnu + hv * self.bnv + self.bnd;
        let v = hu * self.cnu + hv * self.cnv + self.cnd;
        state.set_texcoord(u, v);

        // Match Java: shade normals are transformed to world space.
        let world_normal = state.transform_normal_object_to_world(&self.normal);
        state.set_normal(world_normal);
        state.set_geo_normal(world_normal);

        if let Some(shader) = inst.get_shader(0) { state.set_shader(Some(shader)); }
        if let Some(modifier) = inst.get_modifier(0) { state.set_modifier(Some(modifier)); }

        // Match Java: basis is built from the *object-space* plane normal.
        state.set_basis(OrthoNormalBasis::make_from_w(&self.normal));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}
