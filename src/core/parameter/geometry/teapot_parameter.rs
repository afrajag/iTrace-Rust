use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct TeapotParameter {
    pub base: GeometryParameter,
    pub subdivs: i32,
    pub smooth: bool,
}

impl TeapotParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            subdivs: 1,
            smooth: false,
        }
    }
}
