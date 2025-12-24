use thiserror::Error;

use crate::image::bitmap::Bitmap;

#[derive(Error, Debug)]
pub enum BitmapError {
    #[error("I/O error: {0}")]
    Io(String),
    #[error("Format error: {0}")]
    Format(String),
    #[error("Unsupported feature: {0}")]
    Unsupported(String),
}

/// Trait for bitmap readers.
pub trait BitmapReader: Send + Sync {
    fn load(&self, filename: &str, is_linear: bool) -> Result<Bitmap, BitmapError>;
}

/// Trait for bitmap writers.
pub trait BitmapWriter: Send + Sync {
    fn save(&self, filename: &str, bitmap: &Bitmap) -> Result<(), BitmapError>;
}
