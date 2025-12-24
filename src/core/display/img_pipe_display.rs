use std::io::{self, Write};

use crate::core::Display;
use crate::image::Color;

/// Render to stdout using the mental ray imgpipe protocol (imf_disp compatible).
pub struct ImgPipeDisplay {
    height: i32,
}

impl Default for ImgPipeDisplay {
    fn default() -> Self {
        Self { height: 0 }
    }
}

impl ImgPipeDisplay {
    fn output_packet(&self, t: i32, d0: i32, d1: i32, d2: i32, d3: i32) {
        let mut out = io::stdout().lock();
        for v in [t, d0, d1, d2, d3] {
            let bytes = v.to_be_bytes();
            // Ignore I/O errors; consumer may have gone away.
            let _ = out.write_all(&bytes);
        }
    }
}

impl Display for ImgPipeDisplay {
    fn image_begin(&mut self, w: i32, h: i32, _bucket_size: i32) {
        self.height = h;
        self.output_packet(5, w, h, f32::to_bits(1.0) as i32, 0);
        let _ = io::stdout().flush();
    }

    fn image_prepare(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _id: i32) {}

    fn image_update(&mut self, x: i32, y: i32, w: i32, h: i32, data: &[Color], _alpha: &[f32]) {
        let xl = x;
        let xh = x + w - 1;
        let yl = self.height - 1 - (y + h - 1);
        let yh = self.height - 1 - y;
        self.output_packet(2, xl, xh, yl, yh);

        let mut rgba = vec![0u8; 4 * (yh - yl + 1) as usize * (xh - xl + 1) as usize];
        for j in 0..h {
            for i in 0..w {
                let idx = ((j * w + i) * 4) as usize;
                let mut c = data[((h - j - 1) * w + i) as usize];
                c.to_non_linear();
                let rgb = c.to_rgb_packed();
                rgba[idx] = ((rgb >> 16) & 0xFF) as u8;
                rgba[idx + 1] = ((rgb >> 8) & 0xFF) as u8;
                rgba[idx + 2] = (rgb & 0xFF) as u8;
                rgba[idx + 3] = 0xFF;
            }
        }
        let mut out = io::stdout().lock();
        let _ = out.write_all(&rgba);
    }

    fn image_fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color, _alpha: f32) {
        let xl = x;
        let xh = x + w - 1;
        let yl = self.height - 1 - (y + h - 1);
        let yh = self.height - 1 - y;
        self.output_packet(2, xl, xh, yl, yh);

        let mut c = color;
        c.to_non_linear();
        let rgb = c.to_rgb_packed();
        let cr = ((rgb >> 16) & 0xFF) as u8;
        let cg = ((rgb >> 8) & 0xFF) as u8;
        let cb = (rgb & 0xFF) as u8;
        let mut rgba = vec![0u8; 4 * (yh - yl + 1) as usize * (xh - xl + 1) as usize];
        for idx in (0..rgba.len()).step_by(4) {
            rgba[idx] = cr;
            rgba[idx + 1] = cg;
            rgba[idx + 2] = cb;
            rgba[idx + 3] = 0xFF;
        }
        let mut out = io::stdout().lock();
        let _ = out.write_all(&rgba);
    }

    fn image_end(&mut self) {
        self.output_packet(4, 0, 0, 0, 0);
        let _ = io::stdout().flush();
    }
}
