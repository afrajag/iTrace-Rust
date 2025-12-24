use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct DiffuseShaderParameter {
    pub name: String,
    pub texture: String,
    pub diffuse: Color,
}

impl DiffuseShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), texture: String::new(), diffuse: Color::WHITE }
    }
}
