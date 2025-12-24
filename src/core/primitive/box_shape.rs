use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState, Tesselatable};
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::system::{Module, UI};
use crate::ITraceAPI;

/// Axis-aligned box primitive mirroring the Java implementation.
#[derive(Clone)]
pub struct BoxShape {
    min: Point3,
    max: Point3,
}

impl Default for BoxShape {
    fn default() -> Self {
        Self { min: Point3::new(-1.0, -1.0, -1.0), max: Point3::new(1.0, 1.0, 1.0) }
    }
}

impl RenderObject for BoxShape {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        let min = pl.get_point("min", self.min);
        let max = pl.get_point("max", self.max);
        if min.x > max.x || min.y > max.y || min.z > max.z {
            UI::print_error(Module::GEOM, "Invalid box bounds: min is greater than max".to_string());
            return false;
        }
        self.min = min;
        self.max = max;
        true
    }
}

impl Tesselatable for BoxShape {
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>> {
        Some(Box::new(self.clone()))
    }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        PrimitiveList::get_world_bounds(self, o2w)
    }
}

impl PrimitiveList for BoxShape {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let mut bounds = BoundingBox::from_components(self.min.x, self.min.y, self.min.z);
        bounds.include_components(self.max.x, self.max.y, self.max.z);
        Some(match o2w {
            Some(m) => m.transform_bbox(&bounds),
            None => bounds,
        })
    }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, bound_index: i32) -> f32 {
        match bound_index {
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
        let mut t_min = f32::NEG_INFINITY;
        let mut t_max = f32::INFINITY;
        let mut side_in = -1;
        let mut side_out = -1;

        let org_x = ray.ox;
        let inv_dir_x = 1.0 / ray.dx;
        let mut t1 = (self.min.x - org_x) * inv_dir_x;
        let mut t2 = (self.max.x - org_x) * inv_dir_x;
        if inv_dir_x > 0.0 {
            if t1 > t_min { t_min = t1; side_in = 0; }
            if t2 < t_max { t_max = t2; side_out = 1; }
        } else {
            if t2 > t_min { t_min = t2; side_in = 1; }
            if t1 < t_max { t_max = t1; side_out = 0; }
        }
        if t_min > t_max {
            return;
        }

        let org_y = ray.oy;
        let inv_dir_y = 1.0 / ray.dy;
        t1 = (self.min.y - org_y) * inv_dir_y;
        t2 = (self.max.y - org_y) * inv_dir_y;
        if inv_dir_y > 0.0 {
            if t1 > t_min { t_min = t1; side_in = 2; }
            if t2 < t_max { t_max = t2; side_out = 3; }
        } else {
            if t2 > t_min { t_min = t2; side_in = 3; }
            if t1 < t_max { t_max = t1; side_out = 2; }
        }
        if t_min > t_max {
            return;
        }

        let org_z = ray.oz;
        let inv_dir_z = 1.0 / ray.dz;
        t1 = (self.min.z - org_z) * inv_dir_z;
        t2 = (self.max.z - org_z) * inv_dir_z;
        if inv_dir_z > 0.0 {
            if t1 > t_min { t_min = t1; side_in = 4; }
            if t2 < t_max { t_max = t2; side_out = 5; }
        } else {
            if t2 > t_min { t_min = t2; side_in = 5; }
            if t1 < t_max { t_max = t1; side_out = 4; }
        }
        if t_min > t_max {
            return;
        }

        if ray.is_inside(t_min) {
            ray.set_max(t_min);
            state.set_intersection(side_in);
        } else if ray.is_inside(t_max) {
            ray.set_max(t_max);
            state.set_intersection(side_out);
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

        let mut p = Point3::default();
        ray.point_into(&mut p);
        state.set_point(p);

        let prim_id = state.primitive_id();
        let mut n = match prim_id {
            0 => Vector3::new(1.0, 0.0, 0.0),
            1 => Vector3::new(-1.0, 0.0, 0.0),
            2 => Vector3::new(0.0, 1.0, 0.0),
            3 => Vector3::new(0.0, -1.0, 0.0),
            4 => Vector3::new(0.0, 0.0, 1.0),
            5 => Vector3::new(0.0, 0.0, -1.0),
            _ => Vector3::default(),
        };
        let time = state.time();
        n = inst.world_to_object(time).transform_transpose_v(&n);
        n.normalize();
        state.set_normal(n);
        state.set_geo_normal(n);

        if let Some(shader) = inst.get_shader(0) {
            state.set_shader(Some(shader));
        }
        if let Some(modifier) = inst.get_modifier(0) {
            state.set_modifier(Some(modifier));
        }
        state.set_basis(OrthoNormalBasis::make_from_w(&n));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}
