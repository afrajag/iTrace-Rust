#[derive(Clone, Debug, PartialEq)]
pub struct PinholeCameraParameter {
    pub name: String,
    pub shutter_open: f32,
    pub shutter_close: f32,
    pub fov: f32,
    pub aspect: f32,
    pub shift_x: f32,
    pub shift_y: f32,
}

impl PinholeCameraParameter {
    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "pinhole0".to_string()),
            shutter_open: 0.0,
            shutter_close: 0.0,
            fov: 90.0,
            aspect: 1.0,
            shift_x: 0.0,
            shift_y: 0.0,
        }
    }
}
