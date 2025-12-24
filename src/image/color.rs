use std::fmt;

use crate::image::rgb_space::RgbSpace;
use crate::math::MathUtils;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Color {
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0 };
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0 };
    pub const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0 };
    pub const GREEN: Color = Color { r: 0.0, g: 1.0, b: 0.0 };
    pub const BLUE: Color = Color { r: 0.0, g: 0.0, b: 1.0 };
    pub const YELLOW: Color = Color { r: 1.0, g: 1.0, b: 0.0 };
    pub const CYAN: Color = Color { r: 0.0, g: 1.0, b: 1.0 };
    pub const MAGENTA: Color = Color { r: 1.0, g: 0.0, b: 1.0 };
    pub const GRAY: Color = Color { r: 0.5, g: 0.5, b: 0.5 };

    const EXPONENT: [f32; 256] = Color::make_exponent();

    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub const fn gray(v: f32) -> Self {
        Self { r: v, g: v, b: v }
    }

    pub fn from_rgb_packed(rgb: i32) -> Self {
        let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
        let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
        let b = (rgb & 0xFF) as f32 / 255.0;
        Self { r, g, b }
    }

    pub fn copy(&self) -> Self {
        *self
    }

    pub fn set(&mut self, r: f32, g: f32, b: f32) -> &mut Self {
        self.r = r;
        self.g = g;
        self.b = b;
        self
    }

    pub fn set_color(&mut self, c: &Color) -> &mut Self {
        self.r = c.r;
        self.g = c.g;
        self.b = c.b;
        self
    }

    pub fn set_rgb(&mut self, rgb: i32) -> &mut Self {
        let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
        let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
        let b = (rgb & 0xFF) as f32 / 255.0;
        self.set(r, g, b)
    }

    pub fn set_rgbe(&mut self, rgbe: i32) -> &mut Self {
        let f = Color::EXPONENT[(rgbe & 0xFF) as usize];
        self.r = f * (((rgbe >> 24) & 0xFF) as f32 + 0.5);
        self.g = f * (((rgbe >> 16) & 0xFF) as f32 + 0.5);
        self.b = f * (((rgbe >> 8) & 0xFF) as f32 + 0.5);
        self
    }

    pub fn is_black(&self) -> bool {
        self.r <= 0.0 && self.g <= 0.0 && self.b <= 0.0
    }

    pub fn is_nan(&self) -> bool {
        self.r.is_nan() || self.g.is_nan() || self.b.is_nan()
    }

    pub fn is_inf(&self) -> bool {
        self.r.is_infinite() || self.g.is_infinite() || self.b.is_infinite()
    }

    pub fn luminance(&self) -> f32 {
        0.2989 * self.r + 0.5866 * self.g + 0.1145 * self.b
    }

    pub fn min(&self) -> f32 {
        MathUtils::min_f(self.r, self.g, self.b)
    }

    pub fn max(&self) -> f32 {
        MathUtils::max_f(self.r, self.g, self.b)
    }

    pub fn average(&self) -> f32 {
        (self.r + self.g + self.b) / 3.0
    }

    pub fn rgb(&self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    /// Alias mirroring the Java API.
    pub fn get_rgb(&self) -> [f32; 3] {
        self.rgb()
    }

    pub fn to_non_linear(&mut self) -> &mut Self {
        let space = RgbSpace::srgb();
        self.r = space.gamma_correct(self.r);
        self.g = space.gamma_correct(self.g);
        self.b = space.gamma_correct(self.b);
        self
    }

    pub fn to_linear(&mut self) -> &mut Self {
        let space = RgbSpace::srgb();
        self.r = space.ungamma_correct(self.r);
        self.g = space.ungamma_correct(self.g);
        self.b = space.ungamma_correct(self.b);
        self
    }

    pub fn to_rgb_packed(&self) -> i32 {
        let ir = MathUtils::clamp_i((self.r * 255.0 + 0.5) as i32, 0, 255);
        let ig = MathUtils::clamp_i((self.g * 255.0 + 0.5) as i32, 0, 255);
        let ib = MathUtils::clamp_i((self.b * 255.0 + 0.5) as i32, 0, 255);
        (ir << 16) | (ig << 8) | ib
    }

    pub fn to_rgba_packed(&self, a: f32) -> i32 {
        let ir = MathUtils::clamp_i((self.r * 255.0 + 0.5) as i32, 0, 255);
        let ig = MathUtils::clamp_i((self.g * 255.0 + 0.5) as i32, 0, 255);
        let ib = MathUtils::clamp_i((self.b * 255.0 + 0.5) as i32, 0, 255);
        let ia = MathUtils::clamp_i((a * 255.0 + 0.5) as i32, 0, 255);
        (ia << 24) | (ir << 16) | (ig << 8) | ib
    }

    pub fn to_rgbe_packed(&self) -> i32 {
        let v = MathUtils::max_f(self.r, self.g, self.b);
        if v < 1e-32 {
            return 0;
        }
        let mut m = v;
        let mut e = 0;
        if v > 1.0 {
            while m > 1.0 {
                m *= 0.5;
                e += 1;
            }
        } else if v <= 0.5 {
            while m <= 0.5 {
                m *= 2.0;
                e -= 1;
            }
        }
        let scale = (m * 255.0) / v;
        let mut c = e + 128;
        c |= ((self.r * scale) as i32) << 24;
        c |= ((self.g * scale) as i32) << 16;
        c |= ((self.b * scale) as i32) << 8;
        c
    }

    pub fn constrain_rgb(&mut self) -> &mut Self {
        let w = -MathUtils::min_f4(0.0, self.r, self.g, self.b);
        if w > 0.0 {
            self.r += w;
            self.g += w;
            self.b += w;
        }
        self
    }

    pub fn add(&mut self, c: &Color) -> &mut Self {
        self.r += c.r;
        self.g += c.g;
        self.b += c.b;
        self
    }

    pub fn add_into<'a>(c1: &'a Color, c2: &'a Color, dest: &'a mut Color) -> &'a mut Color {
        dest.r = c1.r + c2.r;
        dest.g = c1.g + c2.g;
        dest.b = c1.b + c2.b;
        dest
    }

    pub fn madd(&mut self, s: f32, c: &Color) -> &mut Self {
        self.r += s * c.r;
        self.g += s * c.g;
        self.b += s * c.b;
        self
    }

    pub fn madd_color(&mut self, s: &Color, c: &Color) -> &mut Self {
        self.r += s.r * c.r;
        self.g += s.g * c.g;
        self.b += s.b * c.b;
        self
    }

    pub fn sub(&mut self, c: &Color) -> &mut Self {
        self.r -= c.r;
        self.g -= c.g;
        self.b -= c.b;
        self
    }

    pub fn sub_into<'a>(c1: &'a Color, c2: &'a Color, dest: &'a mut Color) -> &'a mut Color {
        dest.r = c1.r - c2.r;
        dest.g = c1.g - c2.g;
        dest.b = c1.b - c2.b;
        dest
    }

    pub fn mul(&mut self, c: &Color) -> &mut Self {
        self.r *= c.r;
        self.g *= c.g;
        self.b *= c.b;
        self
    }

    pub fn mul_into<'a>(c1: &'a Color, c2: &'a Color, dest: &'a mut Color) -> &'a mut Color {
        dest.r = c1.r * c2.r;
        dest.g = c1.g * c2.g;
        dest.b = c1.b * c2.b;
        dest
    }

    pub fn scale(&mut self, s: f32) -> &mut Self {
        self.r *= s;
        self.g *= s;
        self.b *= s;
        self
    }

    pub fn scale_into<'a>(s: f32, c: &'a Color, dest: &'a mut Color) -> &'a mut Color {
        dest.r = s * c.r;
        dest.g = s * c.g;
        dest.b = s * c.b;
        dest
    }

    pub fn div(&mut self, c: &Color) -> &mut Self {
        self.r /= c.r;
        self.g /= c.g;
        self.b /= c.b;
        self
    }

    pub fn div_into<'a>(c1: &'a Color, c2: &'a Color, dest: &'a mut Color) -> &'a mut Color {
        dest.r = c1.r / c2.r;
        dest.g = c1.g / c2.g;
        dest.b = c1.b / c2.b;
        dest
    }

    pub fn exp(&mut self) -> &mut Self {
        self.r = self.r.exp();
        self.g = self.g.exp();
        self.b = self.b.exp();
        self
    }

    pub fn opposite(&mut self) -> &mut Self {
        self.r = 1.0 - self.r;
        self.g = 1.0 - self.g;
        self.b = 1.0 - self.b;
        self
    }

    pub fn clamp(&mut self, min: f32, max: f32) -> &mut Self {
        self.r = MathUtils::clamp_f(self.r, min, max);
        self.g = MathUtils::clamp_f(self.g, min, max);
        self.b = MathUtils::clamp_f(self.b, min, max);
        self
    }

    pub fn blend<'a>(c1: &'a Color, c2: &'a Color, t: f32, dest: &'a mut Color) -> &'a mut Color {
        dest.r = (1.0 - t) * c1.r + t * c2.r;
        dest.g = (1.0 - t) * c1.g + t * c2.g;
        dest.b = (1.0 - t) * c1.b + t * c2.b;
        dest
    }

    pub fn blend_mask<'a>(c1: &'a Color, c2: &'a Color, mask: &'a Color, dest: &'a mut Color) -> &'a mut Color {
        dest.r = (1.0 - mask.r) * c1.r + mask.r * c2.r;
        dest.g = (1.0 - mask.g) * c1.g + mask.g * c2.g;
        dest.b = (1.0 - mask.b) * c1.b + mask.b * c2.b;
        dest
    }

    pub fn has_contrast(c1: &Color, c2: &Color, thresh: f32) -> bool {
        if ((c1.r - c2.r).abs() / (c1.r + c2.r)) > thresh {
            return true;
        }
        if ((c1.g - c2.g).abs() / (c1.g + c2.g)) > thresh {
            return true;
        }
        if ((c1.b - c2.b).abs() / (c1.b + c2.b)) > thresh {
            return true;
        }
        false
    }

    const fn make_exponent() -> [f32; 256] {
        let mut table = [0.0; 256];
        let mut i = 1;
        table[0] = 0.0;
        while i < 256 {
            let mut f = 1.0f32;
            let e = (i as i32) - (128 + 8);
            if e > 0 {
                let mut j = 0;
                while j < e {
                    f *= 2.0;
                    j += 1;
                }
            } else {
                let mut j = 0;
                while j < -e {
                    f *= 0.5;
                    j += 1;
                }
            }
            table[i] = f;
            i += 1;
        }
        table
    }
}

impl Default for Color {
    fn default() -> Self {
        Color::BLACK
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:.3}, {:.3}, {:.3})", self.r, self.g, self.b)
    }
}
