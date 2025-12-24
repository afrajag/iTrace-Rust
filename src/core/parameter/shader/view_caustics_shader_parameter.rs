#[derive(Clone, Debug, PartialEq)]
pub struct ViewCausticsShaderParameter {
    pub name: String,
}

impl ViewCausticsShaderParameter {
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}
