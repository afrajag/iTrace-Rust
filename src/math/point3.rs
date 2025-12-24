use std::fmt;
use std::hash::{Hash, Hasher};

use super::vector3::Vector3;

#[derive(Copy, Clone, Debug, Default)]
pub struct Point3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Point3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn from_point(p: &Point3) -> Self {
        *p
    }

    pub fn get(&self, i: usize) -> f32 {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    pub fn distance_to(&self, p: &Point3) -> f32 {
        self.distance_to_components(p.x, p.y, p.z)
    }

    pub fn distance_to_components(&self, px: f32, py: f32, pz: f32) -> f32 {
        let dx = self.x - px;
        let dy = self.y - py;
        let dz = self.z - pz;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn distance_to_squared(&self, p: &Point3) -> f32 {
        self.distance_to_squared_components(p.x, p.y, p.z)
    }

    pub fn distance_to_squared_components(&self, px: f32, py: f32, pz: f32) -> f32 {
        let dx = self.x - px;
        let dy = self.y - py;
        let dz = self.z - pz;
        dx * dx + dy * dy + dz * dz
    }

    pub fn set(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self.z = z;
        self
    }

    pub fn set_point(&mut self, p: &Point3) -> &mut Self {
        self.x = p.x;
        self.y = p.y;
        self.z = p.z;
        self
    }

    pub fn add<'a>(p: &Point3, v: &Vector3, dest: &'a mut Point3) -> &'a mut Point3 {
        dest.x = p.x + v.x;
        dest.y = p.y + v.y;
        dest.z = p.z + v.z;
        dest
    }

    pub fn sub<'a>(p1: &Point3, p2: &Point3, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = p1.x - p2.x;
        dest.y = p1.y - p2.y;
        dest.z = p1.z - p2.z;
        dest
    }

    pub fn mid<'a>(p1: &Point3, p2: &Point3, dest: &'a mut Point3) -> &'a mut Point3 {
        dest.x = 0.5 * (p1.x + p2.x);
        dest.y = 0.5 * (p1.y + p2.y);
        dest.z = 0.5 * (p1.z + p2.z);
        dest
    }

    pub fn blend<'a>(p0: &Point3, p1: &Point3, blend: f32, dest: &'a mut Point3) -> &'a mut Point3 {
        dest.x = (1.0 - blend) * p0.x + blend * p1.x;
        dest.y = (1.0 - blend) * p0.y + blend * p1.y;
        dest.z = (1.0 - blend) * p0.z + blend * p1.z;
        dest
    }

    pub fn normal(p0: &Point3, p1: &Point3, p2: &Point3) -> Vector3 {
        let edge1x = p1.x - p0.x;
        let edge1y = p1.y - p0.y;
        let edge1z = p1.z - p0.z;
        let edge2x = p2.x - p0.x;
        let edge2y = p2.y - p0.y;
        let edge2z = p2.z - p0.z;
        Vector3::new(
            edge1y * edge2z - edge1z * edge2y,
            edge1z * edge2x - edge1x * edge2z,
            edge1x * edge2y - edge1y * edge2x,
        )
    }

    pub fn normal_into<'a>(p0: &Point3, p1: &Point3, p2: &Point3, dest: &'a mut Vector3) -> &'a mut Vector3 {
        let edge1x = p1.x - p0.x;
        let edge1y = p1.y - p0.y;
        let edge1z = p1.z - p0.z;
        let edge2x = p2.x - p0.x;
        let edge2y = p2.y - p0.y;
        let edge2z = p2.z - p0.z;
        dest.x = edge1y * edge2z - edge1z * edge2y;
        dest.y = edge1z * edge2x - edge1x * edge2z;
        dest.z = edge1x * edge2y - edge1y * edge2x;
        dest
    }
}

impl fmt::Display for Point3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:.2}, {:.2}, {:.2})", self.x, self.y, self.z)
    }
}

impl PartialEq for Point3 {
    fn eq(&self, other: &Self) -> bool {
        self.x.to_bits() == other.x.to_bits()
            && self.y.to_bits() == other.y.to_bits()
            && self.z.to_bits() == other.z.to_bits()
    }
}

impl Eq for Point3 {}

impl Hash for Point3 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
        self.z.to_bits().hash(state);
    }
}
