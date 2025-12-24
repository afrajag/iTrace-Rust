use crate::core::{PrimitiveList, RenderObject, Tesselatable};
use crate::core::tesselatable::{patch_data::TEAPOT_PATCHES, BezierMesh};
use crate::math::{BoundingBox, Matrix4};
use crate::ITraceAPI;

#[derive(Clone)]
pub struct Teapot {
    mesh: BezierMesh,
}

impl Teapot {
    pub fn new() -> Self {
        Self { mesh: BezierMesh::new_with_patches(TEAPOT_PATCHES.to_vec()) }
    }
}

impl Default for Teapot {
    fn default() -> Self {
        Self::new()
    }
}

impl Tesselatable for Teapot {
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>> {
        self.mesh.tesselate()
    }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        self.mesh.get_world_bounds(o2w)
    }
}

impl RenderObject for Teapot {
    fn update(&mut self, pl: &mut crate::core::ParameterList, api: &mut ITraceAPI) -> bool {
        self.mesh.set_patches(TEAPOT_PATCHES.to_vec());
        self.mesh.update(pl, api)
    }
}
