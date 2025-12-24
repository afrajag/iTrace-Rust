use super::geometry_parameter::GeometryParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct GenericMeshParameter {
    pub base: GeometryParameter,
    pub points: Vec<f32>,
    pub triangles: Vec<i32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub face_varying_normals: bool,
    pub face_varying_textures: bool,
    pub face_shaders: Vec<i32>,
}

impl GenericMeshParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            base: GeometryParameter::new(name),
            points: Vec::new(),
            triangles: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            face_varying_normals: false,
            face_varying_textures: false,
            face_shaders: Vec::new(),
        }
    }
}
