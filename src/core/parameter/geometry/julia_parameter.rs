use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct JuliaParameter {
    pub base: GeometryParameter,
    pub cx: f32,
    pub cy: f32,
    pub cz: f32,
    pub cw: f32,
    pub iterations: i32,
    pub epsilon: f32,
}

impl JuliaParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            cx: 0.0,
            cy: 0.0,
            cz: 0.0,
            cw: 0.0,
            iterations: 1,
            epsilon: 0.0,
        }
    }
}
