use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct AmbientOcclusionGIParameter {
    pub bright: Color,
    pub dark: Color,
    pub samples: i32,
    pub max_dist: f32,
}

impl AmbientOcclusionGIParameter {
    pub const PARAM_BRIGHT: &'static str = "gi.ambocc.bright";
    pub const PARAM_DARK: &'static str = "gi.ambocc.dark";
    pub const PARAM_SAMPLES: &'static str = "gi.ambocc.samples";
    pub const PARAM_MAXDIST: &'static str = "gi.ambocc.maxdist";

    pub fn new() -> Self {
        Self {
            bright: Color::WHITE,
            dark: Color::BLACK,
            samples: 0,
            max_dist: 0.0,
        }
    }
}
