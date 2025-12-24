use crate::core::{Display, Options, Scene};

/// Image sampling algorithm responsible for rendering an image.
pub trait ImageSampler: Send + Sync {
    /// Prepares the sampler for rendering a w x h image.
    fn prepare(&mut self, options: &Options, scene: &Scene, width: i32, height: i32) -> bool;

    /// Renders the image into the supplied display.
    fn render(&mut self, display: &mut dyn Display);
}

pub mod null_sampler;

pub use null_sampler::NullSampler;
