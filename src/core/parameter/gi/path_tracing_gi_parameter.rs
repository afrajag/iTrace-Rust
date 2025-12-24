#[derive(Clone, Debug, PartialEq)]
pub struct PathTracingGIParameter {
    pub samples: i32,
}

impl PathTracingGIParameter {
    pub const PARAM_SAMPLES: &'static str = "gi.path.samples";

    pub fn new() -> Self {
        Self { samples: 0 }
    }
}
