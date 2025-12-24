use crate::math::{Point3, Vector3};
use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct PlaneParameter {
    pub base: GeometryParameter,
    pub center: Option<Point3>,
    pub point1: Option<Point3>,
    pub point2: Option<Point3>,
    pub normal: Option<Vector3>,
}

impl PlaneParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            center: None,
            point1: None,
            point2: None,
            normal: None,
        }
    }
}
