use crate::image::Color;
use crate::math::Vector3;

#[derive(Clone, Debug, PartialEq)]
pub struct FakeGIParameter {
    pub ground: Color,
    pub sky: Color,
    pub up: Vector3,
}

impl FakeGIParameter {
    pub const PARAM_SKY: &'static str = "gi.fake.sky";
    pub const PARAM_GROUND: &'static str = "gi.fake.ground";
    pub const PARAM_UP: &'static str = "gi.fake.up";

    pub fn new() -> Self {
        Self {
            ground: Color::BLACK,
            sky: Color::WHITE,
            up: Vector3::new(0.0, 1.0, 0.0),
        }
    }
}
