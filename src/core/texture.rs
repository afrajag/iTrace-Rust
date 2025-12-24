use std::sync::{Arc, Mutex};

use crate::image::{Bitmap, Color};
use crate::math::{MathUtils, OrthoNormalBasis, Vector3};
use crate::plugin_registry::PluginRegistry;
use crate::system::{FileUtils, Module, UI};

struct TextureInner {
    bitmap: Option<Arc<Bitmap>>,
    loaded: bool,
}

/// Represents a 2D texture with lazy bitmap loading and filtering helpers.
pub struct Texture {
    filename: String,
    is_linear: bool,
    flip_y: bool,
    inner: Mutex<TextureInner>,
}

impl Texture {
    pub(crate) fn new(filename: impl Into<String>, is_linear: bool) -> Self {
        let filename: String = filename.into();
        // Match Java's bitmap readers for standard ImageIO formats (JPG/PNG/BMP), which load
        // pixels bottom-up (y is flipped). HDR and some other formats do not apply this flip.
        let flip_y = FileUtils::get_extension(&filename)
            .map(|e| {
                let e = e.to_ascii_lowercase();
                matches!(e.as_str(), "jpg" | "jpeg" | "png" | "bmp")
            })
            .unwrap_or(false);
        Self {
            filename,
            is_linear,
            flip_y,
            inner: Mutex::new(TextureInner { bitmap: None, loaded: false }),
        }
    }

    fn load_locked(&self, inner: &mut TextureInner) {
        if inner.loaded {
            return;
        }

        let fallback = || Arc::new(Bitmap::new(1, 1, Color::BLACK));
        let extension = FileUtils::get_extension(&self.filename);

        let mut bitmap: Option<Bitmap> = None;

        if let Some(ext) = extension {
            UI::print_info(Module::TEX, format!("Reading texture bitmap from: \"{}\" ...", self.filename));
            let reader = PluginRegistry::bitmap_reader_plugins().lock().unwrap().create_object(&ext);
            if let Some(reader) = reader {
                match reader.load(&self.filename, self.is_linear) {
                    Ok(bmp) => {
                        if bmp.width() > 0 && bmp.height() > 0 {
                            bitmap = Some(bmp);
                        }
                    }
                    Err(e) => {
                        UI::print_error(Module::TEX, format!("{}", e));
                    }
                }
            }
        } else {
            UI::print_error(Module::TEX, "Unable to determine bitmap extension");
        }

        if let Some(bmp) = bitmap {
            UI::print_detailed(
                Module::TEX,
                format!("Texture bitmap reading complete: {}x{} pixels found", bmp.width(), bmp.height()),
            );
            inner.bitmap = Some(Arc::new(bmp));
        } else {
            UI::print_error(Module::TEX, "Bitmap reading failed");
            inner.bitmap = Some(fallback());
        }

        inner.loaded = true;
    }

    fn get_bitmap(&self) -> Arc<Bitmap> {
        let mut inner = self.inner.lock().unwrap();
        if !inner.loaded {
            self.load_locked(&mut inner);
        }
        inner
            .bitmap
            .as_ref()
            .cloned()
            .unwrap_or_else(|| Arc::new(Bitmap::new(1, 1, Color::BLACK)))
    }

    /// Access the underlying bitmap, forcing a load if needed.
    pub fn bitmap(&self) -> Arc<Bitmap> {
        self.get_bitmap()
    }

    /// Fetch filtered color at (x,y) using hermite interpolation and tiled coordinates.
    pub fn get_pixel(&self, mut x: f32, mut y: f32) -> Color {
        let bitmap = self.get_bitmap();
        x = MathUtils::frac(x);
        y = MathUtils::frac(y);
        if self.flip_y {
            // In Java, y=0 samples the bottom scanline. Our Bitmap storage is top-down.
            // Flip V to match convention for these formats.
            y = 1.0 - y;
        }
        let dx = x * (bitmap.width() as f32 - 1.0);
        let dy = y * (bitmap.height() as f32 - 1.0);
        let ix0 = dx as usize;
        let iy0 = dy as usize;
        let ix1 = (ix0 + 1) % bitmap.width();
        let iy1 = (iy0 + 1) % bitmap.height();
        let mut u = dx - ix0 as f32;
        let mut v = dy - iy0 as f32;
        u = u * u * (3.0 - (2.0 * u));
        v = v * v * (3.0 - (2.0 * v));
        let k00 = (1.0 - u) * (1.0 - v);
        let c00 = bitmap.get_pixel(ix0, iy0);
        let k01 = (1.0 - u) * v;
        let c01 = bitmap.get_pixel(ix0, iy1);
        let k10 = u * (1.0 - v);
        let c10 = bitmap.get_pixel(ix1, iy0);
        let k11 = u * v;
        let c11 = bitmap.get_pixel(ix1, iy1);

        let mut c = Color::BLACK;
        Color::scale_into(k00, &c00, &mut c);
        c.madd(k01, &c01);
        c.madd(k10, &c10);
        c.madd(k11, &c11);
        c
    }

    /// Normal lookup treating texture as a tangent-space normal map.
    pub fn get_normal(&self, x: f32, y: f32, basis: &OrthoNormalBasis) -> Vector3 {
        let rgb = self.get_pixel(x, y).get_rgb();
        let tangent = Vector3::new(2.0 * rgb[0] - 1.0, 2.0 * rgb[1] - 1.0, 2.0 * rgb[2] - 1.0);
        let mut n = basis.transform(&tangent);
        n.normalize();
        n
    }

    /// Bump gradient lookup using luminance differences in texture space.
    pub fn get_bump(&self, x: f32, y: f32, basis: &OrthoNormalBasis, scale: f32) -> Vector3 {
        let bitmap = self.get_bitmap();
        let dx = 1.0 / bitmap.width() as f32;
        let dy = 1.0 / bitmap.height() as f32;
        let b0 = self.get_pixel(x, y).luminance();
        let bx = self.get_pixel(x + dx, y).luminance();
        let by = self.get_pixel(x, y + dy).luminance();
        let bump = Vector3::new(scale * (b0 - bx), scale * (b0 - by), 1.0);
        let mut n = basis.transform(&bump);
        n.normalize();
        n
    }
}
