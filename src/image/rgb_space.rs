use std::sync::OnceLock;

use crate::image::{Color, XyzColor};
use crate::math::MathUtils;

pub struct RgbSpace {
    gamma: f32,
    break_point: f32,
    slope: f32,
    slope_match: f32,
    segment_offset: f32,
    xr: f32,
    yr: f32,
    zr: f32,
    xg: f32,
    yg: f32,
    zg: f32,
    xb: f32,
    yb: f32,
    zb: f32,
    rx: f32,
    ry: f32,
    rz: f32,
    gx: f32,
    gy: f32,
    gz: f32,
    bx: f32,
    by: f32,
    bz: f32,
    gamma_curve: [u8; 256],
    inv_gamma_curve: [u8; 256],
}

impl RgbSpace {
    fn new(x_red: f32, y_red: f32, x_green: f32, y_green: f32, x_blue: f32, y_blue: f32, x_white: f32, y_white: f32, gamma: f32, break_point: f32) -> Self {
        let (slope, slope_match, segment_offset) = if break_point > 0.0 {
            let slope = 1.0 / (gamma / break_point.powf(1.0 / gamma - 1.0) - gamma * break_point + break_point);
            let slope_match = gamma * slope / break_point.powf(1.0 / gamma - 1.0);
            let segment_offset = slope_match * break_point.powf(1.0 / gamma) - slope * break_point;
            (slope, slope_match, segment_offset)
        } else {
            (1.0, 1.0, 0.0)
        };

        let mut gamma_curve = [0u8; 256];
        let mut inv_gamma_curve = [0u8; 256];
        for i in 0..256 {
            let c = i as f32 / 255.0;
            gamma_curve[i] = MathUtils::clamp_i((RgbSpace::gamma_correct_value(c, gamma, break_point, slope, slope_match, segment_offset) * 255.0 + 0.5) as i32, 0, 255) as u8;
            inv_gamma_curve[i] = MathUtils::clamp_i((RgbSpace::ungamma_correct_value(c, gamma, break_point, slope, slope_match, segment_offset) * 255.0 + 0.5) as i32, 0, 255) as u8;
        }

        let xr = x_red;
        let yr = y_red;
        let zr = 1.0 - (xr + yr);
        let xg = x_green;
        let yg = y_green;
        let zg = 1.0 - (xg + yg);
        let xb = x_blue;
        let yb = y_blue;
        let zb = 1.0 - (xb + yb);

        let xw = x_white;
        let yw = y_white;
        let zw = 1.0 - (xw + yw);

        let rx = (yg * zb) - (yb * zg);
        let ry = (xb * zg) - (xg * zb);
        let rz = (xg * yb) - (xb * yg);
        let gx = (yb * zr) - (yr * zb);
        let gy = (xr * zb) - (xb * zr);
        let gz = (xb * yr) - (xr * yb);
        let bx = (yr * zg) - (yg * zr);
        let by = (xg * zr) - (xr * zg);
        let bz = (xr * yg) - (xg * yr);

        let rw = ((rx * xw) + (ry * yw) + (rz * zw)) / yw;
        let gw = ((gx * xw) + (gy * yw) + (gz * zw)) / yw;
        let bw = ((bx * xw) + (by * yw) + (bz * zw)) / yw;

        let rx = rx / rw;
        let ry = ry / rw;
        let rz = rz / rw;
        let gx = gx / gw;
        let gy = gy / gw;
        let gz = gz / gw;
        let bx = bx / bw;
        let by = by / bw;
        let bz = bz / bw;

        let s = 1.0 / (rx * (gy * bz - by * gz) - ry * (gx * bz - bx * gz) + rz * (gx * by - bx * gy));
        let xr = s * (gy * bz - gz * by);
        let xg = s * (rz * by - ry * bz);
        let xb = s * (ry * gz - rz * gy);
        let yr = s * (gz * bx - gx * bz);
        let yg = s * (rx * bz - rz * bx);
        let yb = s * (rz * gx - rx * gz);
        let zr = s * (gx * by - gy * bx);
        let zg = s * (ry * bx - rx * by);
        let zb = s * (rx * gy - ry * gx);

        Self {
            gamma,
            break_point,
            slope,
            slope_match,
            segment_offset,
            xr,
            yr,
            zr,
            xg,
            yg,
            zg,
            xb,
            yb,
            zb,
            rx,
            ry,
            rz,
            gx,
            gy,
            gz,
            bx,
            by,
            bz,
            gamma_curve,
            inv_gamma_curve,
        }
    }

    pub fn convert_xyz_to_rgb(&self, xyz: &XyzColor) -> Color {
        let r = (self.rx * xyz.x) + (self.ry * xyz.y) + (self.rz * xyz.z);
        let g = (self.gx * xyz.x) + (self.gy * xyz.y) + (self.gz * xyz.z);
        let b = (self.bx * xyz.x) + (self.by * xyz.y) + (self.bz * xyz.z);
        Color::new(r, g, b)
    }

    pub fn convert_rgb_to_xyz(&self, color: &Color) -> XyzColor {
        let rgb = color.rgb();
        let x = (self.xr * rgb[0]) + (self.xg * rgb[1]) + (self.xb * rgb[2]);
        let y = (self.yr * rgb[0]) + (self.yg * rgb[1]) + (self.yb * rgb[2]);
        let z = (self.zr * rgb[0]) + (self.zg * rgb[1]) + (self.zb * rgb[2]);
        XyzColor::new(x, y, z)
    }

    pub fn inside_gamut(&self, r: f32, g: f32, b: f32) -> bool {
        r >= 0.0 && g >= 0.0 && b >= 0.0
    }

    pub fn gamma_correct(&self, v: f32) -> f32 {
        RgbSpace::gamma_correct_value(v, self.gamma, self.break_point, self.slope, self.slope_match, self.segment_offset)
    }

    pub fn ungamma_correct(&self, v: f32) -> f32 {
        RgbSpace::ungamma_correct_value(v, self.gamma, self.break_point, self.slope, self.slope_match, self.segment_offset)
    }

    pub fn rgb_to_non_linear_u32(&self, rgb: i32) -> i32 {
        let rp = self.gamma_curve[((rgb >> 16) & 0xFF) as usize] as i32;
        let gp = self.gamma_curve[((rgb >> 8) & 0xFF) as usize] as i32;
        let bp = self.gamma_curve[(rgb & 0xFF) as usize] as i32;
        (rp << 16) | (gp << 8) | bp
    }

    pub fn rgb_to_linear_u32(&self, rgb: i32) -> i32 {
        let rp = self.inv_gamma_curve[((rgb >> 16) & 0xFF) as usize] as i32;
        let gp = self.inv_gamma_curve[((rgb >> 8) & 0xFF) as usize] as i32;
        let bp = self.inv_gamma_curve[(rgb & 0xFF) as usize] as i32;
        (rp << 16) | (gp << 8) | bp
    }

    pub fn rgb_to_non_linear_byte(&self, r: u8) -> u8 {
        self.gamma_curve[r as usize]
    }

    pub fn rgb_to_linear_byte(&self, r: u8) -> u8 {
        self.inv_gamma_curve[r as usize]
    }

    fn gamma_correct_value(v: f32, gamma: f32, break_point: f32, slope: f32, slope_match: f32, segment_offset: f32) -> f32 {
        if v <= 0.0 {
            0.0
        } else if v >= 1.0 {
            1.0
        } else if v <= break_point {
            slope * v
        } else {
            slope_match * v.powf(1.0 / gamma) - segment_offset
        }
    }

    fn ungamma_correct_value(vp: f32, gamma: f32, break_point: f32, slope: f32, slope_match: f32, segment_offset: f32) -> f32 {
        if vp <= 0.0 {
            0.0
        } else if vp >= 1.0 {
            1.0
        } else if vp <= break_point * slope {
            vp / slope
        } else {
            ((vp + segment_offset) / slope_match).powf(gamma)
        }
    }

    pub fn adobe() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6400, 0.3300, 0.2100, 0.7100, 0.1500, 0.0600, 0.31271, 0.32902, 2.2, 0.0))
    }

    pub fn apple() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6250, 0.3400, 0.2800, 0.5950, 0.1550, 0.0700, 0.31271, 0.32902, 1.8, 0.0))
    }

    pub fn ntsc() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6700, 0.3300, 0.2100, 0.7100, 0.1400, 0.0800, 0.31010, 0.31620, 20.0 / 9.0, 0.018))
    }

    pub fn hdtv() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6400, 0.3300, 0.3000, 0.6000, 0.1500, 0.0600, 0.31271, 0.32902, 20.0 / 9.0, 0.018))
    }

    pub fn srgb() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6400, 0.3300, 0.3000, 0.6000, 0.1500, 0.0600, 0.31271, 0.32902, 2.4, 0.00304))
    }

    pub fn cie() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.7350, 0.2650, 0.2740, 0.7170, 0.1670, 0.0090, 1.0 / 3.0, 1.0 / 3.0, 2.2, 0.0))
    }

    pub fn ebu() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6400, 0.3300, 0.2900, 0.6000, 0.1500, 0.0600, 0.31271, 0.32902, 20.0 / 9.0, 0.018))
    }

    pub fn smpte_c() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6300, 0.3400, 0.3100, 0.5950, 0.1550, 0.0700, 0.31271, 0.32902, 20.0 / 9.0, 0.018))
    }

    pub fn smpte_240m() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.6300, 0.3400, 0.3100, 0.5950, 0.1550, 0.0700, 0.31271, 0.32902, 20.0 / 9.0, 0.018))
    }

    pub fn wide_gamut() -> &'static RgbSpace {
        static SPACE: OnceLock<RgbSpace> = OnceLock::new();
        SPACE.get_or_init(|| RgbSpace::new(0.7347, 0.2653, 0.1152, 0.8264, 0.1566, 0.0177, 0.3457, 0.3585, 2.2, 0.0))
    }
}
