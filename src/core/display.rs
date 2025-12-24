use crate::image::Color;

pub mod buffer_display;
pub mod file_display;
pub mod img_pipe_display;
pub mod frame_display;

/// Represents an image output device.
pub trait Display: Send + Sync {
    /// Notifies the display of the image size and bucket size prior to rendering.
    fn image_begin(&mut self, width: i32, height: i32, bucket_size: i32);

    /// Prepares the display to receive a bucket at the given location.
    fn image_prepare(&mut self, x: i32, y: i32, width: i32, height: i32, id: i32);

    /// Updates the display with a bucket of color data and optional alpha mask.
    fn image_update(&mut self, x: i32, y: i32, width: i32, height: i32, data: &[Color], alpha: &[f32]);

    /// Fills a region with a flat color for progressive rendering.
    fn image_fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color, alpha: f32);

    /// Indicates that rendering is complete and resources can be flushed.
    fn image_end(&mut self);
}
