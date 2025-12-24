use crate::core::primitive_list::PrimitiveList;
use crate::core::RenderObject;
use crate::math::{BoundingBox, Matrix4};

/// Object that can be tesselated into renderable primitives.
pub trait Tesselatable: RenderObject + Send + Sync {
    /// Generates primitives; returns None on failure.
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>>;

    /// Computes world-space bounds for the object or None if unknown.
    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox>;
}

pub mod bezier_mesh;
pub mod file_mesh;
pub mod gumbo;
pub(crate) mod patch_data;
pub mod teapot;

pub use bezier_mesh::BezierMesh;
pub use file_mesh::FileMesh;
pub use gumbo::Gumbo;
pub use teapot::Teapot;
