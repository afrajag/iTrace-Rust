use std::sync::Arc;

use crate::core::{IntersectionState, PrimitiveList};
use crate::core::ray::Ray;

/// Intersection accelerator for a primitive aggregate.
pub trait AccelerationStructure: Send + Sync {
    /// Builds internal data structures for the provided primitives.
    fn build(&mut self, primitives: Arc<dyn PrimitiveList>);

    /// Intersects a ray (in local space) against the accelerated primitives.
    fn intersect(&self, ray: &mut Ray, state: &mut IntersectionState);
}
