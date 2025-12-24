use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct WardShaderParameter {
    pub name: String,
    pub texture: String,
    pub diffuse: Color,
    pub specular: Color,
    pub samples: i32,
    pub roughness_x: f32,
    pub roughness_y: f32,
}

impl WardShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            texture: String::new(),
            diffuse: Color::GRAY,
            specular: Color::GRAY,
            samples: 4,
            roughness_x: 0.1,
            roughness_y: 0.1,
        }
    }
}
