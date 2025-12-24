use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct BezierMeshParameter {
    pub base: GeometryParameter,
    pub nu: i32,
    pub nv: i32,
    pub uwrap: bool,
    pub vwrap: bool,
    pub points: Vec<f32>,
    pub subdivs: i32,
    pub smooth: bool,
}

impl BezierMeshParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            nu: 0,
            nv: 0,
            uwrap: false,
            vwrap: false,
            points: Vec::new(),
            subdivs: 1,
            smooth: false,
        }
    }
}
