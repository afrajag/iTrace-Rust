use crate::math::Point3;
use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct BoxParameter {
    pub base: GeometryParameter,
    pub min: Option<Point3>,
    pub max: Option<Point3>,
}

impl BoxParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            min: None,
            max: None,
        }
    }
}
