use super::modifier_parameter::ModifierParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct PerlinModifierParameter {
    pub base: ModifierParameter,
    pub function: i32,
    pub size: f32,
    pub scale: f32,
}

impl PerlinModifierParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: ModifierParameter::new(name),
            function: 0,
            size: 0.0,
            scale: 0.0,
        }
    }
}
