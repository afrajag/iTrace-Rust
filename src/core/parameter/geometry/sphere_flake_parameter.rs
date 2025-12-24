use crate::math::Vector3;
use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct SphereFlakeParameter {
    pub base: GeometryParameter,
    pub level: i32,
    pub radius: f32,
    pub axis: Vector3,
}

impl SphereFlakeParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            level: 2,
            radius: 1.0,
            axis: Vector3::new(0.0, 0.0, 1.0),
        }
    }
}
