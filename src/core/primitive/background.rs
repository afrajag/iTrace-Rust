use crate::core::{ParameterList, PrimitiveList, RenderObject, ShadingState};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4};
use crate::ITraceAPI;

/// Background primitive used to attach a shader for rays that miss all geometry.
#[derive(Default, Clone)]
pub struct Background;

impl RenderObject for Background {
    fn update(&mut self, _pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool { true }
}

impl PrimitiveList for Background {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> { None }

    fn get_num_primitives(&self) -> i32 { 1 }

    fn get_primitive_bound(&self, _prim_id: i32, _i: i32) -> f32 { 0.0 }

    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut crate::core::IntersectionState) {
        if ray.max() == f32::INFINITY {
            state.set_intersection(0);
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        if state.depth() == 0 {
            let inst_ptr = state.instance_ptr();
            if inst_ptr.is_null() {
                return;
            }
            // Safety: pointer originates from the scene's owned instance list.
            let inst = unsafe { &*inst_ptr };
            if let Some(shader) = inst.get_shader(0) {
                state.set_shader(Some(shader));
            }
        }
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}
