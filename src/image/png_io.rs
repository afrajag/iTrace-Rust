use image::{io::Reader as ImageReader, DynamicImage, GenericImageView, Pixel, RgbImage};

use crate::image::{Bitmap, BitmapError, BitmapReader, BitmapWriter, Color};

pub struct PngBitmapIO;

impl BitmapReader for PngBitmapIO {
    fn load(&self, filename: &str, is_linear: bool) -> Result<Bitmap, BitmapError> {
        let img = ImageReader::open(filename)
            .map_err(|e| BitmapError::Io(e.to_string()))?
            .with_guessed_format()
            .map_err(|e| BitmapError::Io(e.to_string()))?
            .decode()
            .map_err(|e| BitmapError::Format(e.to_string()))?;
        decode_dynamic(img, is_linear)
    }
}

impl BitmapWriter for PngBitmapIO {
    fn save(&self, filename: &str, bitmap: &Bitmap) -> Result<(), BitmapError> {
        let mut img = RgbImage::new(bitmap.width() as u32, bitmap.height() as u32);
        for y in 0..bitmap.height() {
            for x in 0..bitmap.width() {
                let mut c = bitmap.get_pixel(x, y);
                c.to_non_linear();
                let rgb = c.get_rgb();
                img.put_pixel(
                    x as u32,
                    y as u32,
                    image::Rgb([
                        clamp_byte(rgb[0]),
                        clamp_byte(rgb[1]),
                        clamp_byte(rgb[2]),
                    ]),
                );
            }
        }
        img.save(filename).map_err(|e| BitmapError::Io(e.to_string()))
    }
}

fn decode_dynamic(img: DynamicImage, is_linear: bool) -> Result<Bitmap, BitmapError> {
    let (w, h) = img.dimensions();
    let mut bmp = Bitmap::new(w as usize, h as usize, Color::BLACK);
    for y in 0..h {
        for x in 0..w {
            let pixel = img.get_pixel(x, y).to_rgb();
            let mut c = Color::new(
                pixel[0] as f32 / 255.0,
                pixel[1] as f32 / 255.0,
                pixel[2] as f32 / 255.0,
            );
            if !is_linear {
                c.to_linear();
            }
            bmp.set_pixel(x as usize, y as usize, c);
        }
    }
    Ok(bmp)
}

fn clamp_byte(v: f32) -> u8 {
    (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}
