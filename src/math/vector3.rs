use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

// Precomputed tables used for encoding/decoding unit vectors into 16-bit representation.
fn trig_tables() -> (&'static [f32; 256], &'static [f32; 256], &'static [f32; 256], &'static [f32; 256]) {
    static COS_THETA: OnceLock<[f32; 256]> = OnceLock::new();
    static SIN_THETA: OnceLock<[f32; 256]> = OnceLock::new();
    static COS_PHI: OnceLock<[f32; 256]> = OnceLock::new();
    static SIN_PHI: OnceLock<[f32; 256]> = OnceLock::new();

    let init = || {
        let mut cos_theta = [0.0f32; 256];
        let mut sin_theta = [0.0f32; 256];
        let mut cos_phi = [0.0f32; 256];
        let mut sin_phi = [0.0f32; 256];
        for i in 0..256 {
            let angle = (i as f64 * std::f64::consts::PI) / 256.0;
            cos_theta[i] = angle.cos() as f32;
            sin_theta[i] = angle.sin() as f32;
            cos_phi[i] = (2.0 * angle).cos() as f32;
            sin_phi[i] = (2.0 * angle).sin() as f32;
        }
        (cos_theta, sin_theta, cos_phi, sin_phi)
    };

    (
        COS_THETA.get_or_init(|| init().0),
        SIN_THETA.get_or_init(|| init().1),
        COS_PHI.get_or_init(|| init().2),
        SIN_PHI.get_or_init(|| init().3),
    )
}

#[derive(Copy, Clone, Debug, Default)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn from_vec(v: &Vector3) -> Self {
        *v
    }

    pub fn decode(n: i16) -> Self {
        let mut dest = Self::default();
        Self::decode_into(n, &mut dest);
        dest
    }

    pub fn decode_into<'a>(n: i16, dest: &'a mut Vector3) -> &'a mut Vector3 {
        let (cos_theta, sin_theta, cos_phi, sin_phi) = trig_tables();
        let encoded = n as u16;
        let t = ((encoded & 0xFF00) >> 8) as usize;
        let p = (encoded & 0x00FF) as usize;
        dest.x = sin_theta[t] * cos_phi[p];
        dest.y = sin_theta[t] * sin_phi[p];
        dest.z = cos_theta[t];
        dest
    }

    pub fn encode(&self) -> i16 {
        let mut theta = (self.z.acos() * (256.0 / std::f32::consts::PI)) as i32;
        if theta > 255 {
            theta = 255;
        }
        let mut phi = (self.y.atan2(self.x) * (128.0 / std::f32::consts::PI)) as i32;
        if phi < 0 {
            phi += 256;
        } else if phi > 255 {
            phi = 255;
        }
        (((theta & 0xFF) << 8) | (phi & 0xFF)) as i16
    }

    pub fn get(&self, i: usize) -> f32 {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    pub fn length(&self) -> f32 {
        self.length_squared().sqrt()
    }

    pub fn length_squared(&self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    pub fn negate(&mut self) -> &mut Self {
        self.x = -self.x;
        self.y = -self.y;
        self.z = -self.z;
        self
    }

    pub fn negate_into<'a>(&self, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = -self.x;
        dest.y = -self.y;
        dest.z = -self.z;
        dest
    }

    pub fn mul(&mut self, s: f32) -> &mut Self {
        self.x *= s;
        self.y *= s;
        self.z *= s;
        self
    }

    pub fn mul_into<'a>(&self, s: f32, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = self.x * s;
        dest.y = self.y * s;
        dest.z = self.z * s;
        dest
    }

    pub fn div(&mut self, d: f32) -> &mut Self {
        self.x /= d;
        self.y /= d;
        self.z /= d;
        self
    }

    pub fn div_into<'a>(&self, d: f32, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = self.x / d;
        dest.y = self.y / d;
        dest.z = self.z / d;
        dest
    }

    pub fn normalize_length(&mut self) -> f32 {
        let n = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        let inv = 1.0 / n;
        self.x *= inv;
        self.y *= inv;
        self.z *= inv;
        n
    }

    pub fn normalize(&mut self) -> &mut Self {
        let inv = 1.0 / (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        self.x *= inv;
        self.y *= inv;
        self.z *= inv;
        self
    }

    pub fn normalize_into<'a>(&self, dest: &'a mut Vector3) -> &'a mut Vector3 {
        let inv = 1.0 / (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        dest.x = self.x * inv;
        dest.y = self.y * inv;
        dest.z = self.z * inv;
        dest
    }

    pub fn set(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self.z = z;
        self
    }

    pub fn set_vec(&mut self, v: &Vector3) -> &mut Self {
        self.x = v.x;
        self.y = v.y;
        self.z = v.z;
        self
    }

    pub fn dot_components(&self, vx: f32, vy: f32, vz: f32) -> f32 {
        vx * self.x + vy * self.y + vz * self.z
    }

    pub fn dot(v1: &Vector3, v2: &Vector3) -> f32 {
        v1.x * v2.x + v1.y * v2.y + v1.z * v2.z
    }

    pub fn cross<'a>(v1: &Vector3, v2: &Vector3, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = v1.y * v2.z - v1.z * v2.y;
        dest.y = v1.z * v2.x - v1.x * v2.z;
        dest.z = v1.x * v2.y - v1.y * v2.x;
        dest
    }

    pub fn add<'a>(v1: &Vector3, v2: &Vector3, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = v1.x + v2.x;
        dest.y = v1.y + v2.y;
        dest.z = v1.z + v2.z;
        dest
    }

    pub fn sub<'a>(v1: &Vector3, v2: &Vector3, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = v1.x - v2.x;
        dest.y = v1.y - v2.y;
        dest.z = v1.z - v2.z;
        dest
    }
}

impl fmt::Display for Vector3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:.2}, {:.2}, {:.2})", self.x, self.y, self.z)
    }
}

impl PartialEq for Vector3 {
    fn eq(&self, other: &Self) -> bool {
        self.x.to_bits() == other.x.to_bits()
            && self.y.to_bits() == other.y.to_bits()
            && self.z.to_bits() == other.z.to_bits()
    }
}

impl Eq for Vector3 {}

impl Hash for Vector3 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
        self.z.to_bits().hash(state);
    }
}
