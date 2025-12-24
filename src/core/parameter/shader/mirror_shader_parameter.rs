use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct MirrorShaderParameter {
    pub name: String,
    pub color: Color,
}

impl MirrorShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), color: Color::WHITE }
    }
}
