use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct FileMeshParameter {
    pub base: GeometryParameter,
    pub filename: String,
    pub smooth_normals: bool,
}

impl FileMeshParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            filename: String::new(),
            smooth_normals: false,
        }
    }
}
