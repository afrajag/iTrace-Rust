use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct ParticlesParameter {
    pub base: GeometryParameter,
    pub num: i32,
    pub radius: f32,
    pub points: Vec<f32>,
}

impl ParticlesParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            num: 0,
            radius: 0.0,
            points: Vec::new(),
        }
    }
}
