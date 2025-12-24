use crate::core::parameter::IlluminationParameter;

#[derive(Clone, Debug, PartialEq)]
pub struct IrrCacheGIParameter {
    pub samples: i32,
    pub tolerance: f32,
    pub min_spacing: f32,
    pub max_spacing: f32,
    pub global: Option<IlluminationParameter>,
}

impl IrrCacheGIParameter {
    pub const PARAM_TOLERANCE: &'static str = "gi.irr-cache.tolerance";
    pub const PARAM_SAMPLES: &'static str = "gi.irr-cache.samples";
    pub const PARAM_MIN_SPACING: &'static str = "gi.irr-cache.min_spacing";
    pub const PARAM_MAX_SPACING: &'static str = "gi.irr-cache.max_spacing";
    pub const PARAM_GLOBAL_EMIT: &'static str = "gi.irr-cache.gmap.emit";
    pub const PARAM_GLOBAL: &'static str = "gi.irr-cache.gmap";
    pub const PARAM_GLOBAL_GATHER: &'static str = "gi.irr-cache.gmap.gather";
    pub const PARAM_GLOBAL_RADIUS: &'static str = "gi.irr-cache.gmap.radius";

    pub fn new() -> Self {
        Self {
            samples: 0,
            tolerance: 0.0,
            min_spacing: 0.0,
            max_spacing: 0.0,
            global: None,
        }
    }
}
