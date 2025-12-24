use super::modifier_parameter::ModifierParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct NormalMapModifierParameter {
    pub base: ModifierParameter,
    pub texture: String,
}

impl NormalMapModifierParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: ModifierParameter::new(name),
            texture: String::new(),
        }
    }
}
