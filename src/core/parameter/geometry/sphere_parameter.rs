use crate::math::Point3;
use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct SphereParameter {
    pub base: GeometryParameter,
    pub center: Option<Point3>,
    pub radius: f32,
}

impl SphereParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            center: None,
            radius: 1.0,
        }
    }
}
