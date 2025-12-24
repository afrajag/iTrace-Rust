use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct AmbientOcclusionShaderParameter {
    pub name: String,
    pub texture: String,
    pub bright: Color,
    pub dark: Color,
    pub samples: i32,
    pub max_dist: f32,
}

impl AmbientOcclusionShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            texture: String::new(),
            bright: Color::WHITE,
            dark: Color::BLACK,
            samples: 32,
            max_dist: f32::INFINITY,
        }
    }
}
