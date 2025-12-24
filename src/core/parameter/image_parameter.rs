/// Constants for image sampling options, aligned with the Java ImageParameter keys.
pub struct ImageParameter;

impl ImageParameter {
    pub const PARAM_AA_CACHE: &'static str = "aa.cache";
    pub const PARAM_AA_CONTRAST: &'static str = "aa.contrast";
    pub const PARAM_AA_DISPLAY: &'static str = "aa.display";
    pub const PARAM_AA_JITTER: &'static str = "aa.jitter";
    pub const PARAM_AA_MIN: &'static str = "aa.min";
    pub const PARAM_AA_MAX: &'static str = "aa.max";
    pub const PARAM_AA_SAMPLES: &'static str = "aa.samples";
    pub const PARAM_RESOLUTION_X: &'static str = "resolutionX";
    pub const PARAM_RESOLUTION_Y: &'static str = "resolutionY";
    pub const PARAM_SAMPLER: &'static str = "sampler";
    pub const PARAM_FILTER: &'static str = "filter";

    pub const FILTER_TRIANGLE: &'static str = "triangle";
    pub const FILTER_GAUSSIAN: &'static str = "gaussian";
    pub const FILTER_MITCHELL: &'static str = "mitchel";
    pub const FILTER_BLACKMAN_HARRIS: &'static str = "blackman-harris";
}
