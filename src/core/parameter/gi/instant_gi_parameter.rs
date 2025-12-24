#[derive(Clone, Debug, PartialEq)]
pub struct InstantGIParameter {
    pub samples: i32,
    pub sets: i32,
    pub bias: f32,
    pub bias_samples: i32,
}

impl InstantGIParameter {
    pub const PARAM_SAMPLES: &'static str = "gi.igi.samples";
    pub const PARAM_SETS: &'static str = "gi.igi.sets";
    pub const PARAM_BIAS: &'static str = "gi.igi.bias";
    pub const PARAM_BIAS_SAMPLES: &'static str = "gi.igi.bias_samples";

    pub fn new() -> Self {
        Self {
            samples: 0,
            sets: 0,
            bias: 0.0,
            bias_samples: 0,
        }
    }
}
