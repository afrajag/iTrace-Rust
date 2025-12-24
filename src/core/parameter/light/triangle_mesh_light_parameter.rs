use crate::image::Color;

#[derive(Clone, Debug, PartialEq)]
pub struct TriangleMeshLightParameter {
    pub name: String,
    pub samples: i32,
    pub radiance: Color,
    pub points: Vec<f32>,
    pub triangles: Vec<i32>,
}

impl TriangleMeshLightParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "meshlight0".to_string()),
            samples: 16,
            radiance: Color::WHITE,
            points: Vec::new(),
            triangles: Vec::new(),
        }
    }
}
