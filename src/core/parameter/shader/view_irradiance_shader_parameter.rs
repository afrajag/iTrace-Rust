#[derive(Clone, Debug, PartialEq)]
pub struct ViewIrradianceShaderParameter {
    pub name: String,
}

impl ViewIrradianceShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}
