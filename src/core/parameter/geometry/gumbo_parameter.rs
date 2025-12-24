use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct GumboParameter {
    pub base: GeometryParameter,
    pub subdivs: i32,
    pub smooth: bool,
}

impl GumboParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            subdivs: 8,
            smooth: true,
        }
    }
}
