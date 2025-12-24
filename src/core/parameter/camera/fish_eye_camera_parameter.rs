#[derive(Clone, Debug, PartialEq)]
pub struct FishEyeCameraParameter {
    pub name: String,
    pub shutter_open: f32,
    pub shutter_close: f32,
}

impl FishEyeCameraParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "fisheye0".to_string()),
            shutter_open: 0.0,
            shutter_close: 0.0,
        }
    }
}
