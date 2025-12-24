#[derive(Clone, Debug, PartialEq)]
pub struct SphericalCameraParameter {
    pub name: String,
    pub shutter_open: f32,
    pub shutter_close: f32,
}

impl SphericalCameraParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "spherical0".to_string()),
            shutter_open: 0.0,
            shutter_close: 0.0,
        }
    }
}
