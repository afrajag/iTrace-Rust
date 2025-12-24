use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct ConstantShaderParameter {
    pub name: String,
    pub color: Color,
}

impl ConstantShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), color: Color::WHITE }
    }
}
