/// Base camera parameter constants mirroring the Java CameraParameter.
pub struct CameraParameter;

impl CameraParameter {
    pub const TYPE_FISH_EYE: &'static str = "fisheye";
    pub const TYPE_PINHOLE: &'static str = "pinhole";
    pub const TYPE_SPHERICAL: &'static str = "spherical";
    pub const TYPE_THINLENS: &'static str = "thinlens";

    pub const PARAM_FOV: &'static str = "fov";
    pub const PARAM_ASPECT: &'static str = "aspect";
    pub const PARAM_SHIFT_X: &'static str = "shift.x";
    pub const PARAM_SHIFT_Y: &'static str = "shift.y";
    pub const PARAM_SHUTTER_OPEN: &'static str = "shutter.open";
    pub const PARAM_SHUTTER_CLOSE: &'static str = "shutter.close";
    pub const PARAM_CAMERA: &'static str = "camera";
}
