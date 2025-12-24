/// Global illumination engine constants mirroring Java GlobalIlluminationParameter.
pub struct GlobalIlluminationParameter;

impl GlobalIlluminationParameter {
    pub const PARAM_ENGINE: &'static str = "gi.engine";

    pub const TYPE_AMBOCC: &'static str = "ambocc";
    pub const TYPE_FAKE: &'static str = "fake";
    pub const TYPE_IGI: &'static str = "igi";
    pub const TYPE_IRR_CACHE: &'static str = "irr-cache";
    pub const TYPE_PATH: &'static str = "path";
    pub const TYPE_NONE: &'static str = "none";
}
