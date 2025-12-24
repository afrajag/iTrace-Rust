use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};

use crate::image::{Bitmap, BitmapError, BitmapReader, BitmapWriter, Color};

/// Minimal Radiance HDR (.hdr) reader/writer using RGBE without RLE.
pub struct HdrBitmapIO;

impl BitmapReader for HdrBitmapIO {
    fn load(&self, filename: &str, _is_linear: bool) -> Result<Bitmap, BitmapError> {
        let file = File::open(filename).map_err(|e| BitmapError::Io(e.to_string()))?;
        let mut reader = BufReader::new(file);
        let mut line = String::new();
        let mut width = 0usize;
        let mut height = 0usize;

        // Read header lines until resolution line is found.
        loop {
            line.clear();
            let n = reader.read_line(&mut line).map_err(|e| BitmapError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim_end();
            if trimmed.starts_with("-Y") || trimmed.starts_with("+Y") {
                // resolution line: -Y <height> +X <width>
                let tokens: Vec<&str> = trimmed.split_whitespace().collect();
                if tokens.len() >= 4 {
                    height = tokens[1].parse::<usize>().map_err(|_| BitmapError::Format("Invalid height".into()))?;
                    width = tokens[3].parse::<usize>().map_err(|_| BitmapError::Format("Invalid width".into()))?;
                    break;
                }
            }
            // Otherwise continue scanning; blank lines are allowed before resolution.
        }

        if width == 0 || height == 0 {
            return Err(BitmapError::Format("Missing resolution line".into()));
        }

        // Radiance HDR commonly uses scanline RLE with RGBE pixels (FORMAT=32-bit_rle_rgbe).
        // Decode into raw RGBE bytes (width*height*4).
        let mut data = vec![0u8; width * height * 4];

        // Helper: read one byte.
        let read_u8 = |r: &mut BufReader<File>| -> Result<u8, BitmapError> {
            let mut b = [0u8; 1];
            r.read_exact(&mut b).map_err(|e| BitmapError::Io(e.to_string()))?;
            Ok(b[0])
        };

        // For small widths, Radiance may store raw RGBE without scanline RLE.
        // We'll attempt RLE first and fall back to raw if the scanline header doesn't match.
        for y in 0..height {
            let mut hdr = [0u8; 4];
            reader.read_exact(&mut hdr).map_err(|e| BitmapError::Io(e.to_string()))?;

            let expected_width = ((hdr[2] as usize) << 8) | (hdr[3] as usize);
            let is_new_rle = hdr[0] == 2 && hdr[1] == 2 && expected_width == width && width >= 8 && width <= 32767;

            if !is_new_rle {
                // Fallback: treat as raw RGBE stream (including the 4 bytes we already read).
                let total = width
                    .checked_mul(height)
                    .and_then(|v| v.checked_mul(4))
                    .ok_or_else(|| BitmapError::Format("HDR dimensions overflow".into()))?;
                if total < 4 {
                    return Err(BitmapError::Format("HDR data too small".into()));
                }
                data[0..4].copy_from_slice(&hdr);
                reader
                    .read_exact(&mut data[4..total])
                    .map_err(|e| BitmapError::Io(e.to_string()))?;
                // Fill bitmap from raw data and return.
                let mut bmp = Bitmap::new(width, height, Color::BLACK);
                for yy in 0..height {
                    for x in 0..width {
                        let idx = (yy * width + x) * 4;
                        let rgbe = (data[idx] as i32) << 24
                            | (data[idx + 1] as i32) << 16
                            | (data[idx + 2] as i32) << 8
                            | (data[idx + 3] as i32);
                        let mut c = Color::BLACK;
                        c.set_rgbe(rgbe);
                        bmp.set_pixel(x, yy, c);
                    }
                }
                return Ok(bmp);
            }

            // Decode per-channel RLE for this scanline.
            let mut scanline = vec![0u8; width * 4];
            for chan in 0..4 {
                let base = chan * width;
                let mut x = 0usize;
                while x < width {
                    let code = read_u8(&mut reader)?;
                    if code > 128 {
                        let run = (code - 128) as usize;
                        if run == 0 || x + run > width {
                            return Err(BitmapError::Format("Invalid HDR RLE run".into()));
                        }
                        let val = read_u8(&mut reader)?;
                        scanline[base + x..base + x + run].fill(val);
                        x += run;
                    } else {
                        let run = code as usize;
                        if run == 0 || x + run > width {
                            return Err(BitmapError::Format("Invalid HDR RLE literal".into()));
                        }
                        reader
                            .read_exact(&mut scanline[base + x..base + x + run])
                            .map_err(|e| BitmapError::Io(e.to_string()))?;
                        x += run;
                    }
                }
            }

            // Interleave channels into output data (RGBE).
            for x in 0..width {
                let out_idx = (y * width + x) * 4;
                data[out_idx] = scanline[x];
                data[out_idx + 1] = scanline[width + x];
                data[out_idx + 2] = scanline[2 * width + x];
                data[out_idx + 3] = scanline[3 * width + x];
            }
        }

        let mut bmp = Bitmap::new(width, height, Color::BLACK);
        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) * 4;
                let rgbe = (data[idx] as i32) << 24
                    | (data[idx + 1] as i32) << 16
                    | (data[idx + 2] as i32) << 8
                    | (data[idx + 3] as i32);
                let mut c = Color::BLACK;
                c.set_rgbe(rgbe);
                bmp.set_pixel(x, y, c);
            }
        }
        Ok(bmp)
    }
}

impl BitmapWriter for HdrBitmapIO {
    fn save(&self, filename: &str, bitmap: &Bitmap) -> Result<(), BitmapError> {
        let mut file = File::create(filename).map_err(|e| BitmapError::Io(e.to_string()))?;
        writeln!(file, "#?RADIANCE")
            .and_then(|_| writeln!(file, "FORMAT=32-bit_rle_rgbe"))
            .and_then(|_| writeln!(file, "EXPOSURE=1.0000000000000"))
            .and_then(|_| writeln!(file))
            .and_then(|_| writeln!(file, "-Y {} +X {}", bitmap.height(), bitmap.width()))
            .map_err(|e| BitmapError::Io(e.to_string()))?;

        let mut buf = Vec::with_capacity(bitmap.width() * bitmap.height() * 4);
        for y in 0..bitmap.height() {
            for x in 0..bitmap.width() {
                let c = bitmap.get_pixel(x, y);
                let rgbe = c.to_rgbe_packed();
                buf.push(((rgbe >> 24) & 0xFF) as u8);
                buf.push(((rgbe >> 16) & 0xFF) as u8);
                buf.push(((rgbe >> 8) & 0xFF) as u8);
                buf.push((rgbe & 0xFF) as u8);
            }
        }
        file.write_all(&buf).map_err(|e| BitmapError::Io(e.to_string()))
    }
}
