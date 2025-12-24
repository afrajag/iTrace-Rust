use std::fmt;

use super::{point3::Point3, vector3::Vector3};

/// 3D axis-aligned bounding box storing minimum and maximum corners.
#[derive(Clone, Debug)]
pub struct BoundingBox {
    minimum: Point3,
    maximum: Point3,
}

impl BoundingBox {
    pub fn new_empty() -> Self {
        Self {
            minimum: Point3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
            maximum: Point3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
        }
    }

    pub fn from_point(p: &Point3) -> Self {
        Self {
            minimum: *p,
            maximum: *p,
        }
    }

    pub fn from_components(x: f32, y: f32, z: f32) -> Self {
        Self {
            minimum: Point3::new(x, y, z),
            maximum: Point3::new(x, y, z),
        }
    }

    pub fn from_size(size: f32) -> Self {
        Self {
            minimum: Point3::new(-size, -size, -size),
            maximum: Point3::new(size, size, size),
        }
    }

    pub fn minimum(&self) -> &Point3 {
        &self.minimum
    }

    pub fn minimum_mut(&mut self) -> &mut Point3 {
        &mut self.minimum
    }

    pub fn maximum(&self) -> &Point3 {
        &self.maximum
    }

    pub fn maximum_mut(&mut self) -> &mut Point3 {
        &mut self.maximum
    }

    pub fn center(&self) -> Point3 {
        let mut c = Point3::default();
        Point3::mid(&self.minimum, &self.maximum, &mut c);
        c
    }

    pub fn corner(&self, i: usize) -> Point3 {
        let x = if (i & 1) == 0 { self.minimum.x } else { self.maximum.x };
        let y = if (i & 2) == 0 { self.minimum.y } else { self.maximum.y };
        let z = if (i & 4) == 0 { self.minimum.z } else { self.maximum.z };
        Point3::new(x, y, z)
    }

    pub fn bound(&self, i: usize) -> f32 {
        match i {
            0 => self.minimum.x,
            1 => self.maximum.x,
            2 => self.minimum.y,
            3 => self.maximum.y,
            4 => self.minimum.z,
            5 => self.maximum.z,
            _ => 0.0,
        }
    }

    pub fn extents(&self) -> Vector3 {
        let mut w = Vector3::default();
        Point3::sub(&self.maximum, &self.minimum, &mut w);
        w
    }

    pub fn area(&self) -> f32 {
        let w = self.extents();
        let ax = w.x.max(0.0);
        let ay = w.y.max(0.0);
        let az = w.z.max(0.0);
        2.0 * (ax * ay + ay * az + az * ax)
    }

    pub fn volume(&self) -> f32 {
        let w = self.extents();
        let ax = w.x.max(0.0);
        let ay = w.y.max(0.0);
        let az = w.z.max(0.0);
        ax * ay * az
    }

    pub fn enlarge_ulps(&mut self) {
        const EPS: f32 = 0.0001;
        fn ulp_like(x: f32) -> f32 {
            // Use a small relative bump scaled by magnitude; std does not expose ulp.
            f32::EPSILON * x.abs().max(1.0)
        }

        self.minimum.x -= EPS.max(ulp_like(self.minimum.x));
        self.minimum.y -= EPS.max(ulp_like(self.minimum.y));
        self.minimum.z -= EPS.max(ulp_like(self.minimum.z));
        self.maximum.x += EPS.max(ulp_like(self.maximum.x));
        self.maximum.y += EPS.max(ulp_like(self.maximum.y));
        self.maximum.z += EPS.max(ulp_like(self.maximum.z));
    }

    pub fn is_empty(&self) -> bool {
        self.maximum.x < self.minimum.x || self.maximum.y < self.minimum.y || self.maximum.z < self.minimum.z
    }

    pub fn intersects(&self, b: &BoundingBox) -> bool {
        self.minimum.x <= b.maximum.x
            && self.maximum.x >= b.minimum.x
            && self.minimum.y <= b.maximum.y
            && self.maximum.y >= b.minimum.y
            && self.minimum.z <= b.maximum.z
            && self.maximum.z >= b.minimum.z
    }

    pub fn contains_point(&self, p: &Point3) -> bool {
        p.x >= self.minimum.x
            && p.x <= self.maximum.x
            && p.y >= self.minimum.y
            && p.y <= self.maximum.y
            && p.z >= self.minimum.z
            && p.z <= self.maximum.z
    }

    pub fn contains_components(&self, x: f32, y: f32, z: f32) -> bool {
        x >= self.minimum.x
            && x <= self.maximum.x
            && y >= self.minimum.y
            && y <= self.maximum.y
            && z >= self.minimum.z
            && z <= self.maximum.z
    }

    pub fn include_point(&mut self, p: &Point3) {
        if p.x < self.minimum.x {
            self.minimum.x = p.x;
        }
        if p.x > self.maximum.x {
            self.maximum.x = p.x;
        }
        if p.y < self.minimum.y {
            self.minimum.y = p.y;
        }
        if p.y > self.maximum.y {
            self.maximum.y = p.y;
        }
        if p.z < self.minimum.z {
            self.minimum.z = p.z;
        }
        if p.z > self.maximum.z {
            self.maximum.z = p.z;
        }
    }

    pub fn include_components(&mut self, x: f32, y: f32, z: f32) {
        if x < self.minimum.x {
            self.minimum.x = x;
        }
        if x > self.maximum.x {
            self.maximum.x = x;
        }
        if y < self.minimum.y {
            self.minimum.y = y;
        }
        if y > self.maximum.y {
            self.maximum.y = y;
        }
        if z < self.minimum.z {
            self.minimum.z = z;
        }
        if z > self.maximum.z {
            self.maximum.z = z;
        }
    }

    pub fn include_box(&mut self, b: &BoundingBox) {
        if b.minimum.x < self.minimum.x {
            self.minimum.x = b.minimum.x;
        }
        if b.maximum.x > self.maximum.x {
            self.maximum.x = b.maximum.x;
        }
        if b.minimum.y < self.minimum.y {
            self.minimum.y = b.minimum.y;
        }
        if b.maximum.y > self.maximum.y {
            self.maximum.y = b.maximum.y;
        }
        if b.minimum.z < self.minimum.z {
            self.minimum.z = b.minimum.z;
        }
        if b.maximum.z > self.maximum.z {
            self.maximum.z = b.maximum.z;
        }
    }
}

impl Default for BoundingBox {
    fn default() -> Self {
        Self::new_empty()
    }
}

impl fmt::Display for BoundingBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({:.2}, {:.2}, {:.2}) to ({:.2}, {:.2}, {:.2})",
            self.minimum.x, self.minimum.y, self.minimum.z, self.maximum.x, self.maximum.y, self.maximum.z
        )
    }
}
