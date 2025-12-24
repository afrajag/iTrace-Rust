use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct BanchoffParameter {
    pub base: GeometryParameter,
}

impl BanchoffParameter {
    pub fn new(name: Option<String>) -> Self {
        Self { base: GeometryParameter::new(name) }
    }
}
