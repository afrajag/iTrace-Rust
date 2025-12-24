use std::sync::Arc;

use crate::core::display::buffer_display::BufferDisplay;
use crate::core::Display;
use crate::image::{BitmapWriter, Color};
use crate::plugin_registry::PluginRegistry;
use crate::system::{Module, UI};

/// Display that buffers into a bitmap and writes to disk at the end.
pub struct FileDisplay {
    inner: BufferDisplay,
    writer: Arc<dyn BitmapWriter>,
    filename: String,
    exposure_stops: f32,
}

impl FileDisplay {
    pub fn new(width: usize, height: usize, writer: Arc<dyn BitmapWriter>, filename: impl Into<String>, exposure_stops: f32) -> Self {
        Self {
            inner: BufferDisplay::new(width, height),
            writer,
            filename: filename.into(),
            exposure_stops,
        }
    }

    /// Convenience: choose bitmap writer by filename extension; returns None if unknown.
    pub fn from_filename(width: usize, height: usize, filename: &str, exposure_stops: f32) -> Option<Self> {
        let ext = filename.rsplit('.').next().unwrap_or("").to_lowercase();
        if ext.is_empty() {
            UI::print_warning(Module::DISP, format!("No file extension for output {}; using buffer display", filename));
            return None;
        }
        let writer = {
            let plugins = PluginRegistry::bitmap_writer_plugins().lock().unwrap();
            plugins.create_object(&ext).map(|w| Arc::from(w))
        };
        match writer {
            Some(w) => Some(Self::new(width, height, w, filename.to_string(), exposure_stops)),
            None => {
                UI::print_warning(Module::DISP, format!("Unknown image format '{}' for {}; using buffer display", ext, filename));
                None
            }
        }
    }
}

impl Display for FileDisplay {
    fn image_begin(&mut self, width: i32, height: i32, bucket_size: i32) {
        self.inner.image_begin(width, height, bucket_size);
    }

    fn image_prepare(&mut self, x: i32, y: i32, width: i32, height: i32, id: i32) {
        self.inner.image_prepare(x, y, width, height, id);
    }

    fn image_update(&mut self, x: i32, y: i32, width: i32, height: i32, data: &[Color], alpha: &[f32]) {
        self.inner.image_update(x, y, width, height, data, alpha);
    }

    fn image_fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color, alpha: f32) {
        self.inner.image_fill(x, y, width, height, color, alpha);
    }

    fn image_end(&mut self) {
        let mut bmp = self.inner.clone().into_bitmap();

        // Optional exposure adjustment (in stops): multiply linear RGB by 2^exposure.
        if self.exposure_stops != 0.0 {
            let scale = 2.0f32.powf(self.exposure_stops);
            for px in bmp.data_mut().iter_mut() {
                px.scale(scale);
            }
        }
        if let Err(err) = self.writer.save(&self.filename, &bmp) {
            eprintln!("Failed to save image {}: {}", self.filename, err);
        }
    }
}
