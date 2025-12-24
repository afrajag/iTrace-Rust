use super::modifier_parameter::ModifierParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct BumpMapModifierParameter {
    pub base: ModifierParameter,
    pub scale: f32,
    pub texture: String,
}

impl BumpMapModifierParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: ModifierParameter::new(name),
            scale: 0.0,
            texture: String::new(),
        }
    }
}
