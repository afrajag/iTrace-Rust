use image::{io::Reader as ImageReader, DynamicImage, GenericImageView, Pixel};

use crate::image::{Bitmap, BitmapError, BitmapReader, Color};

pub struct JpegBitmapIO;

impl BitmapReader for JpegBitmapIO {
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
