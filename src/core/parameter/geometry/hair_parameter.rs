use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct HairParameter {
    pub base: GeometryParameter,
    pub segments: i32,
    pub width: f32,
    pub points: Vec<f32>,
}

impl HairParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            segments: 0,
            width: 0.0,
            points: Vec::new(),
        }
    }
}
