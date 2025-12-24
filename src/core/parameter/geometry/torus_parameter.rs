use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct TorusParameter {
    pub base: GeometryParameter,
    pub radius_inner: f32,
    pub radius_outer: f32,
}

impl TorusParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            radius_inner: 0.0,
            radius_outer: 0.0,
        }
    }
}
