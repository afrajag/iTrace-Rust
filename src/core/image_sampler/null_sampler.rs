use crate::core::{Display, ImageSampler, Options, Scene};
use crate::system::{Module, UI};

/// Null image sampler that logs when invoked.
pub struct NullSampler;

impl ImageSampler for NullSampler {
    fn prepare(&mut self, _options: &Options, _scene: &Scene, _width: i32, _height: i32) -> bool {
        true
    }

    fn render(&mut self, _display: &mut dyn Display) {
        UI::print_warning(Module::IMG, "NullSampler render called - no output produced".to_string());
    }
}
