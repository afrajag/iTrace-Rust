use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct PhongShaderParameter {
    pub name: String,
    pub texture: String,
    pub diffuse: Color,
    pub specular: Color,
    pub power: f32,
    pub samples: i32,
}

impl PhongShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            texture: String::new(),
            diffuse: Color::GRAY,
            specular: Color::GRAY,
            power: 20.0,
            samples: 4,
        }
    }
}
