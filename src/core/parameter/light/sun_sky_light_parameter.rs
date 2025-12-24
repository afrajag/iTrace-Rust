use crate::image::Color;
use crate::math::Vector3;

#[derive(Clone, Debug, PartialEq)]
pub struct SunSkyLightParameter {
    pub name: String,
    pub up: Vector3,
    pub east: Vector3,
    pub sun_direction: Vector3,
    pub turbidity: f32,
    pub samples: i32,
    pub extend_sky: bool,
    pub ground_color: Option<Color>,
}

impl SunSkyLightParameter {
    pub const PARAM_TURBIDITY: &'static str = "turbidity";
    pub const PARAM_SUN_DIRECTION: &'static str = "sundir";
    pub const PARAM_EAST: &'static str = "east";
    pub const PARAM_UP: &'static str = "up";
    pub const PARAM_GROUND_EXTENDSKY: &'static str = "ground.extendsky";
    pub const PARAM_GROUND_COLOR: &'static str = "ground.color";

    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "sunsky0".to_string()),
            up: Vector3::new(0.0, 1.0, 0.0),
            east: Vector3::new(1.0, 0.0, 0.0),
            sun_direction: Vector3::new(0.0, 1.0, 0.0),
            turbidity: 4.0,
            samples: 64,
            extend_sky: false,
            ground_color: None,
        }
    }
}
