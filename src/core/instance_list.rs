use std::sync::Arc;

use crate::core::{IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::instance::Instance;
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4};
use crate::ITraceAPI;

/// Aggregate of instances (and optional light instances) exposed as a primitive list.
#[derive(Clone)]
pub struct InstanceList {
    instances: Vec<Arc<Instance>>,
    lights: Vec<Arc<Instance>>,
}

impl Default for InstanceList {
    fn default() -> Self {
        Self { instances: Vec::new(), lights: Vec::new() }
    }
}

impl InstanceList {
    pub fn new(instances: Vec<Arc<Instance>>) -> Self {
        Self { instances, lights: Vec::new() }
    }

    pub fn instances(&self) -> &[Arc<Instance>] {
        &self.instances
    }

    pub fn light_instances(&self) -> &[Arc<Instance>] {
        &self.lights
    }

    pub fn add_light_source_instances(&mut self, lights: Vec<Arc<Instance>>) {
        self.lights = lights;
    }

    pub fn clear_light_sources(&mut self) {
        self.lights.clear();
    }

    pub fn total_primitives(&self) -> usize {
        self.instances.len() + self.lights.len()
    }

    fn pick_instance(&self, prim_id: i32) -> Option<&Arc<Instance>> {
        let idx = prim_id as usize;
        if idx < self.instances.len() {
            self.instances.get(idx)
        } else {
            let lidx = idx - self.instances.len();
            self.lights.get(lidx)
        }
    }
}

impl PrimitiveList for InstanceList {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let mut bounds = BoundingBox::new_empty();
        let mut any = false;
        for inst in self.instances.iter().chain(self.lights.iter()) {
            if let Some(b) = inst.get_bounds() {
                bounds.include_box(b);
                any = true;
            }
        }
        if any { Some(bounds) } else { None }
    }

    fn get_num_primitives(&self) -> i32 {
        (self.instances.len() + self.lights.len()) as i32
    }

    fn get_primitive_bound(&self, prim_id: i32, i: i32) -> f32 {
        let idx = prim_id as usize;
        if idx < self.instances.len() {
            self.instances[idx].get_bounds().map(|b| b.bound(i as usize)).unwrap_or(0.0)
        } else {
            let lidx = idx - self.instances.len();
            self.lights.get(lidx).and_then(|inst| inst.get_bounds()).map(|b| b.bound(i as usize)).unwrap_or(0.0)
        }
    }

    fn intersect_primitive(&self, ray: &mut Ray, prim_id: i32, state: &mut IntersectionState) {
        if let Some(inst) = self.pick_instance(prim_id) {
            inst.intersect(ray, state);
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        let inst_ptr = state.instance_ptr();
        if inst_ptr.is_null() {
            return;
        }
        // Safety: pointer originates from the scene's owned instance list.
        unsafe { (&*inst_ptr).prepare_shading_state(state) };
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> {
        None
    }
}

impl RenderObject for InstanceList {
    fn update(&mut self, _pl: &mut crate::core::ParameterList, _api: &mut ITraceAPI) -> bool {
        true
    }
}
