use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct ShinyShaderParameter {
    pub name: String,
    pub texture: String,
    pub diffuse: Color,
    pub shininess: f32,
}

impl ShinyShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), texture: String::new(), diffuse: Color::GRAY, shininess: 0.5 }
    }
}
