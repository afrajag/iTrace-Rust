use crate::image::Color;
use crate::math::Point3;

#[derive(Clone, Debug, PartialEq)]
pub struct SphereLightParameter {
    pub name: String,
    pub radiance: Color,
    pub samples: i32,
    pub center: Point3,
    pub radius: f32,
}

impl SphereLightParameter {
    pub const PARAM_RADIUS: &'static str = "radius";
    pub const PARAM_CENTER: &'static str = "center";

    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "spherelight0".to_string()),
            radiance: Color::WHITE,
            samples: 16,
            center: Point3::new(0.0, 0.0, 0.0),
            radius: 1.0,
        }
    }
}
