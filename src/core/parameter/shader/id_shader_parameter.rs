#[derive(Clone, Debug, PartialEq)]
pub struct IDShaderParameter {
    pub name: String,
}

impl IDShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}
