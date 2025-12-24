use crate::math::Matrix4;

/// Container for motion transform data; currently a lightweight holder around matrices and times.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformParameter {
    pub times: Option<Vec<f32>>,
    pub transforms: Vec<Matrix4>,
    pub interpolation: String,
}

impl Default for TransformParameter {
    fn default() -> Self {
        Self {
            times: None,
            transforms: vec![Matrix4::IDENTITY],
            interpolation: "none".to_string(),
        }
    }
}

impl TransformParameter {
    pub fn translation(x: f32, y: f32, z: f32) -> Self {
        Self { times: None, transforms: vec![Matrix4::translation(x, y, z)], interpolation: "none".to_string() }
    }

    pub fn rotate_x(angle_radians: f32) -> Self {
        Self { times: None, transforms: vec![Matrix4::rotate_x(angle_radians)], interpolation: "none".to_string() }
    }

    pub fn rotate_y(angle_radians: f32) -> Self {
        Self { times: None, transforms: vec![Matrix4::rotate_y(angle_radians)], interpolation: "none".to_string() }
    }

    pub fn rotate_z(angle_radians: f32) -> Self {
        Self { times: None, transforms: vec![Matrix4::rotate_z(angle_radians)], interpolation: "none".to_string() }
    }

    pub fn scale_uniform(s: f32) -> Self {
        Self { times: None, transforms: vec![Matrix4::scale_uniform(s)], interpolation: "none".to_string() }
    }

    pub fn scale(x: f32, y: f32, z: f32) -> Self {
        Self { times: None, transforms: vec![Matrix4::scale(x, y, z)], interpolation: "none".to_string() }
    }
}
