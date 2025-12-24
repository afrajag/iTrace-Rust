/// Container for instance-level attributes; currently a data holder mirroring Java getters/setters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstanceParameter {
    pub name: Option<String>,
    pub geometry: Option<String>,
    pub shaders: Option<Vec<String>>,
    pub modifiers: Option<Vec<String>>,
    pub transform: Option<crate::core::parameter::TransformParameter>,
}
