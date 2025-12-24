use crate::image::Color;
use crate::math::{Point3, Vector3};

#[derive(Clone, Debug, PartialEq)]
pub struct DirectionalLightParameter {
    pub name: String,
    pub source: Point3,
    pub direction: Vector3,
    pub radius: f32,
    pub radiance: Color,
}

impl Default for DirectionalLightParameter {
    fn default() -> Self {
        Self {
            name: "directional0".to_string(),
            source: Point3::new(0.0, 0.0, 0.0),
            direction: Vector3::new(0.0, 0.0, -1.0),
            radius: 0.0,
            radiance: Color::WHITE,
        }
    }
}

impl DirectionalLightParameter {
    pub const PARAM_SOURCE: &'static str = "source";
    pub const PARAM_DIRECTION: &'static str = "dir";
    pub const PARAM_RADIUS: &'static str = "radius";

    pub fn new(name: Option<String>) -> Self {
        let mut d = DirectionalLightParameter::default();
        if let Some(n) = name {
            d.name = n;
        }
        d
    }
}
