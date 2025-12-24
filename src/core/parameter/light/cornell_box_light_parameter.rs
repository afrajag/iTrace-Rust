use crate::image::Color;
use crate::math::Point3;

#[derive(Clone, Debug, PartialEq)]
pub struct CornellBoxLightParameter {
    pub name: String,
    pub samples: i32,
    pub min: Point3,
    pub max: Point3,
    pub left: Color,
    pub right: Color,
    pub top: Color,
    pub bottom: Color,
    pub back: Color,
    pub radiance: Color,
}

impl CornellBoxLightParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "cornellbox0".to_string()),
            samples: 16,
            min: Point3::new(-1.0, -1.0, -1.0),
            max: Point3::new(1.0, 1.0, 1.0),
            left: Color::RED,
            right: Color::GREEN,
            top: Color::WHITE,
            bottom: Color::WHITE,
            back: Color::WHITE,
            radiance: Color::WHITE,
        }
    }
}
