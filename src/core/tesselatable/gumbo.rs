use crate::core::tesselatable::{patch_data::GUMBO_PATCHES, BezierMesh};
use crate::core::{PrimitiveList, RenderObject, Tesselatable};
use crate::math::{BoundingBox, Matrix4};
use crate::ITraceAPI;

#[derive(Clone)]
pub struct Gumbo {
    mesh: BezierMesh,
}

impl Gumbo {
    pub fn new() -> Self {
        Self { mesh: BezierMesh::new_with_patches(GUMBO_PATCHES.to_vec()) }
    }
}

impl Default for Gumbo {
    fn default() -> Self {
        Self::new()
    }
}

impl Tesselatable for Gumbo {
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>> {
        self.mesh.tesselate()
    }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        self.mesh.get_world_bounds(o2w)
    }
}

impl RenderObject for Gumbo {
    fn update(&mut self, pl: &mut crate::core::ParameterList, api: &mut ITraceAPI) -> bool {
        self.mesh.set_patches(GUMBO_PATCHES.to_vec());
        self.mesh.update(pl, api)
    }
}
