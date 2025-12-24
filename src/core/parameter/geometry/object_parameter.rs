use crate::core::parameter::InstanceParameter;

/// Base geometry/object parameter constants and shared fields.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectParameter {
    pub name: String,
    pub accel: String,
    pub instance: Option<InstanceParameter>,
}

impl Default for ObjectParameter {
    fn default() -> Self {
        Self {
            name: "none".to_string(),
            accel: String::new(),
            instance: None,
        }
    }
}

impl ObjectParameter {
    pub const TYPE_BANCHOFF: &'static str = "banchoff";
    pub const TYPE_BEZIER_MESH: &'static str = "bezier_mesh";
    pub const TYPE_BOX: &'static str = "box";
    pub const TYPE_CYLINDER: &'static str = "cylinder";
    pub const TYPE_GUMBO: &'static str = "gumbo";
    pub const TYPE_HAIR: &'static str = "hair";
    pub const TYPE_JULIA: &'static str = "julia";
    pub const TYPE_TORUS: &'static str = "torus";
    pub const TYPE_SPHERE: &'static str = "sphere";
    pub const TYPE_SPHEREFLAKE: &'static str = "sphereflake";
    pub const TYPE_PARTICLES: &'static str = "particles";
    pub const TYPE_PLANE: &'static str = "plane";
    pub const TYPE_TEAPOT: &'static str = "teapot";
    pub const TYPE_TRIANGLE_MESH: &'static str = "triangle_mesh";
    pub const TYPE_FILE_MESH: &'static str = "file_mesh";

    pub const PARAM_ACCEL: &'static str = "accel";

    pub fn new(name: Option<String>) -> Self {
        let mut base = Self::default();
        if let Some(n) = name { base.name = n; }
        base
    }
}
