#[derive(Clone, Debug, PartialEq)]
pub struct ViewGlobalShaderParameter {
    pub name: String,
}

impl ViewGlobalShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}
