use crate::image::Color;
use crate::math::Point3;

#[derive(Clone, Debug, PartialEq)]
pub struct PointLightParameter {
    pub name: String,
    pub center: Point3,
    pub power: Color,
}

impl PointLightParameter {
    pub const PARAM_CENTER: &'static str = "center";
    pub const PARAM_POWER: &'static str = "power";

    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "pointlight0".to_string()),
            center: Point3::new(0.0, 0.0, 0.0),
            power: Color::WHITE,
        }
    }
}
