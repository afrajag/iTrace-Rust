use crate::math::Vector3;

#[derive(Clone, Debug, PartialEq)]
pub struct ImageBasedLightParameter {
    pub name: String,
    pub texture: String,
    pub center: Vector3,
    pub up: Vector3,
    pub fixed: bool,
    pub samples: i32,
    pub low_samples: i32,
}

impl ImageBasedLightParameter {
    pub const PARAM_TEXTURE: &'static str = "texture";
    pub const PARAM_CENTER: &'static str = "center";
    pub const PARAM_UP: &'static str = "up";
    pub const PARAM_FIXED: &'static str = "fixed";
    // Java key is "lowsamples" (no underscore)
    pub const PARAM_LOW_SAMPLES: &'static str = "lowsamples";

    pub fn new(name: Option<String>) -> Self {
        Self {
            name: name.unwrap_or_else(|| "ibl0".to_string()),
            texture: String::new(),
            center: Vector3::new(0.0, 0.0, 0.0),
            up: Vector3::new(0.0, 1.0, 0.0),
            fixed: false,
            // Default chosen to match historical behavior.
            samples: 32,
            // Java ImageBasedLightParameter.lowSamples defaults to 0 (meaning "use samples")
            low_samples: 0,
        }
    }
}
