/// Base light parameter constants, mirroring Java LightParameter.
pub struct LightParameter;

impl LightParameter {
    pub const PARAM_RADIANCE: &'static str = "radiance";
    pub const PARAM_SAMPLES: &'static str = "samples";

    pub const TYPE_CORNELL_BOX: &'static str = "cornell_box";
    pub const TYPE_DIRECTIONAL: &'static str = "directional";
    pub const TYPE_IMAGE_BASED: &'static str = "ibl";
    pub const TYPE_POINTLIGHT: &'static str = "point";
    pub const TYPE_SPHERE: &'static str = "sphere";
    pub const TYPE_SUNSKY: &'static str = "sunsky";
    pub const TYPE_TRIANGLE_MESH: &'static str = "triangle_mesh";
}
