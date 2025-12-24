use crate::image::Color;
use crate::math::MathUtils;

/// Helper utilities for encoding image buffers for file output.
pub struct ColorEncoder;

impl ColorEncoder {
    pub fn unpremult(colors: &[Color], alpha: &[f32]) -> Vec<Color> {
        colors.iter().zip(alpha.iter()).map(|(c, a)| {
            let mut copy = c.copy();
            copy.scale(1.0 / *a);
            copy
        }).collect()
    }

    pub fn unlinearize(colors: &[Color]) -> Vec<Color> {
        colors.iter().map(|c| {
            let mut copy = c.copy();
            copy.to_non_linear();
            copy
        }).collect()
    }

    pub fn quantize_rgb8(colors: &[Color]) -> Vec<u8> {
        let mut out = Vec::with_capacity(colors.len() * 3);
        for c in colors {
            let rgb = c.get_rgb();
            out.push(MathUtils::clamp_i((rgb[0] * 255.0 + 0.5) as i32, 0, 255) as u8);
            out.push(MathUtils::clamp_i((rgb[1] * 255.0 + 0.5) as i32, 0, 255) as u8);
            out.push(MathUtils::clamp_i((rgb[2] * 255.0 + 0.5) as i32, 0, 255) as u8);
        }
        out
    }

    pub fn quantize_rgba8(colors: &[Color], alpha: &[f32]) -> Vec<u8> {
        let mut out = Vec::with_capacity(colors.len() * 4);
        for (i, c) in colors.iter().enumerate() {
            let rgb = c.get_rgb();
            out.push(MathUtils::clamp_i((rgb[0] * 255.0 + 0.5) as i32, 0, 255) as u8);
            out.push(MathUtils::clamp_i((rgb[1] * 255.0 + 0.5) as i32, 0, 255) as u8);
            out.push(MathUtils::clamp_i((rgb[2] * 255.0 + 0.5) as i32, 0, 255) as u8);
            out.push(MathUtils::clamp_i((alpha[i] * 255.0 + 0.5) as i32, 0, 255) as u8);
        }
        out
    }

    pub fn encode_rgbe(colors: &[Color]) -> Vec<i32> {
        let mut out = Vec::with_capacity(colors.len());
        for c in colors {
            out.push(c.to_rgbe_packed());
        }
        out
    }
}
