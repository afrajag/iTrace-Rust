use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct UberShaderParameter {
    pub name: String,
    pub diffuse: Color,
    pub diffuse_blend: f32,
    pub diffuse_texture: String,
    pub specular: Color,
    pub specular_blend: f32,
    pub specular_texture: String,
    pub samples: i32,
    pub glossyness: f32,
}

impl UberShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            diffuse: Color::GRAY,
            diffuse_blend: 1.0,
            diffuse_texture: String::new(),
            specular: Color::GRAY,
            specular_blend: 1.0,
            specular_texture: String::new(),
            samples: 4,
            glossyness: 0.0,
        }
    }
}
