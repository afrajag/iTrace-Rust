use std::any::Any;

use crate::core::{IntersectionState, RenderObject, ShadingState};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4};

/// Aggregate of renderable primitives in object space.
pub trait PrimitiveList: RenderObject + Send + Sync {
    fn as_any(&self) -> &dyn Any;
    /// Computes object bounds in world space for the given transform.
    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox>;

    /// Number of primitives contained.
    fn get_num_primitives(&self) -> i32;

    /// Returns the requested primitive bound component (min/max per axis).
    fn get_primitive_bound(&self, prim_id: i32, bound_index: i32) -> f32;

    /// Intersects the given primitive in local space.
    fn intersect_primitive(&self, ray: &mut Ray, prim_id: i32, state: &mut IntersectionState);

    /// Populates shading data for the given intersection state.
    fn prepare_shading_state(&self, state: &mut ShadingState);

    /// Creates a baking-oriented primitive list if supported.
    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>>;
}
