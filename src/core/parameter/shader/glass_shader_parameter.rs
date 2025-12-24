use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct GlassShaderParameter {
    pub name: String,
    pub eta: f32,
    pub color: Color,
    pub absorption_distance: f32,
    pub absorption_color: Color,
}

impl GlassShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            eta: 1.3,
            color: Color::WHITE,
            absorption_distance: 0.0,
            absorption_color: Color::GRAY,
        }
    }
}
