pub struct MathUtils;

impl MathUtils {
    pub fn clamp_i(x: i32, min: i32, max: i32) -> i32 {
        if x > max {
            max
        } else if x > min {
            x
        } else {
            min
        }
    }

    pub fn clamp_f(x: f32, min: f32, max: f32) -> f32 {
        if x > max {
            max
        } else if x > min {
            x
        } else {
            min
        }
    }

    pub fn clamp_d(x: f64, min: f64, max: f64) -> f64 {
        if x > max {
            max
        } else if x > min {
            x
        } else {
            min
        }
    }

    pub fn min_i(a: i32, b: i32, c: i32) -> i32 {
        let mut r = a;
        if r > b {
            r = b;
        }
        if r > c {
            r = c;
        }
        r
    }

    pub fn min_f(a: f32, b: f32, c: f32) -> f32 {
        let mut r = a;
        if r > b {
            r = b;
        }
        if r > c {
            r = c;
        }
        r
    }

    pub fn min_d(a: f64, b: f64, c: f64) -> f64 {
        let mut r = a;
        if r > b {
            r = b;
        }
        if r > c {
            r = c;
        }
        r
    }

    pub fn min_f4(a: f32, b: f32, c: f32, d: f32) -> f32 {
        let mut r = a;
        if r > b {
            r = b;
        }
        if r > c {
            r = c;
        }
        if r > d {
            r = d;
        }
        r
    }

    pub fn max_i(a: i32, b: i32, c: i32) -> i32 {
        let mut r = a;
        if r < b {
            r = b;
        }
        if r < c {
            r = c;
        }
        r
    }

    pub fn max_f(a: f32, b: f32, c: f32) -> f32 {
        let mut r = a;
        if r < b {
            r = b;
        }
        if r < c {
            r = c;
        }
        r
    }

    pub fn max_d(a: f64, b: f64, c: f64) -> f64 {
        let mut r = a;
        if r < b {
            r = b;
        }
        if r < c {
            r = c;
        }
        r
    }

    pub fn max_f4(a: f32, b: f32, c: f32, d: f32) -> f32 {
        let mut r = a;
        if r < b {
            r = b;
        }
        if r < c {
            r = c;
        }
        if r < d {
            r = d;
        }
        r
    }

    pub fn smooth_step(a: f32, b: f32, x: f32) -> f32 {
        if x <= a {
            return 0.0;
        }
        if x >= b {
            return 1.0;
        }
        let t = Self::clamp_f((x - a) / (b - a), 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn frac(x: f32) -> f32 {
        if x < 0.0 {
            x - x as i32 as f32 + 1.0
        } else {
            x - x as i32 as f32
        }
    }

    pub fn fast_pow(a: f32, b: f32) -> f32 {
        // This follows the original fast power approximation used by iTrace.
        let mut x = a.to_bits() as f32;
        x *= 1.0 / (1 << 23) as f32;
        x = x - 127.0;
        let mut y = x - x.floor();
        let b_adj = b * (x + (y - y * y) * 0.346_607);
        y = b_adj - b_adj.floor();
        y = (y - y * y) * 0.339_71;
        f32::from_bits(((b_adj + 127.0 - y) * (1 << 23) as f32) as u32)
    }
}
