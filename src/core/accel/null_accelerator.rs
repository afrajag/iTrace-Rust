use std::sync::Arc;

use crate::core::{AccelerationStructure, IntersectionState, PrimitiveList};
use crate::core::ray::Ray;

#[derive(Default)]
pub struct NullAccelerator {
    primitives: Option<Arc<dyn PrimitiveList>>,
    count: i32,
}

impl AccelerationStructure for NullAccelerator {
    fn build(&mut self, primitives: Arc<dyn PrimitiveList>) {
        self.count = primitives.get_num_primitives();
        self.primitives = Some(primitives);
    }

    fn intersect(&self, ray: &mut Ray, state: &mut IntersectionState) {
        if let Some(prims) = &self.primitives {
            for i in 0..self.count {
                prims.intersect_primitive(ray, i, state);
            }
        }
    }
}
