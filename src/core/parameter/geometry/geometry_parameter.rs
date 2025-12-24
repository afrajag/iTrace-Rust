use super::object_parameter::ObjectParameter;

/// Geometry parameter base mirroring Java GeometryParameter (extends ObjectParameter).
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryParameter {
    pub base: ObjectParameter,
}

impl GeometryParameter {
    pub fn new(name: Option<String>) -> Self {
        Self { base: ObjectParameter::new(name) }
    }
}
