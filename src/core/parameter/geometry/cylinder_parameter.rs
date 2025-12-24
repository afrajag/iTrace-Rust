use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct CylinderParameter {
    pub base: GeometryParameter,
}

impl CylinderParameter {
    pub fn new(name: Option<String>) -> Self {
        Self { base: GeometryParameter::new(name) }
    }
}
