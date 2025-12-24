use crate::math::{Matrix4, Point3, Vector3};

// EPSILON is 0. Self-intersection avoidance is handled via
// ShadingState bias/origin offsets.
const EPSILON: f32 = 0.0;

#[derive(Copy, Clone, Debug)]
pub struct Ray {
    pub ox: f32,
    pub oy: f32,
    pub oz: f32,
    pub dx: f32,
    pub dy: f32,
    pub dz: f32,
    t_min: f32,
    t_max: f32,
}

impl Ray {
    pub fn new(ox: f32, oy: f32, oz: f32, dx: f32, dy: f32, dz: f32) -> Self {
        let mut ray = Self { ox, oy, oz, dx, dy, dz, t_min: EPSILON, t_max: f32::INFINITY };
        ray.normalize();
        ray
    }

    pub fn from_point_dir(origin: &Point3, dir: &Vector3) -> Self {
        Self::new(origin.x, origin.y, origin.z, dir.x, dir.y, dir.z)
    }

    pub fn from_points(a: &Point3, b: &Point3) -> Self {
        let mut dx = b.x - a.x;
        let mut dy = b.y - a.y;
        let mut dz = b.z - a.z;
        // Match Java: float n = (float) Math.sqrt(dx*dx + dy*dy + dz*dz);
        let len = ((dx * dx + dy * dy + dz * dz) as f64).sqrt() as f32;
        let inv_len = 1.0f32 / len;
        dx *= inv_len;
        dy *= inv_len;
        dz *= inv_len;
        Self { ox: a.x, oy: a.y, oz: a.z, dx, dy, dz, t_min: EPSILON, t_max: len - EPSILON }
    }

    pub fn transform(&self, m: Option<&Matrix4>) -> Self {
        if let Some(mat) = m {
            Self {
                ox: mat.transform_px(self.ox, self.oy, self.oz),
                oy: mat.transform_py(self.ox, self.oy, self.oz),
                oz: mat.transform_pz(self.ox, self.oy, self.oz),
                dx: mat.transform_vx(self.dx, self.dy, self.dz),
                dy: mat.transform_vy(self.dx, self.dy, self.dz),
                dz: mat.transform_vz(self.dx, self.dy, self.dz),
                t_min: self.t_min,
                t_max: self.t_max,
            }
        } else {
            *self
        }
    }

    pub fn normalize(&mut self) {
        // Match Java: float in = 1.0f / (float) Math.sqrt(dx*dx + dy*dy + dz*dz);
        let inv = 1.0f32 / ((self.dx * self.dx + self.dy * self.dy + self.dz * self.dz) as f64).sqrt() as f32;
        self.dx *= inv;
        self.dy *= inv;
        self.dz *= inv;
    }

    pub fn min(&self) -> f32 {
        self.t_min
    }

    pub fn max(&self) -> f32 {
        self.t_max
    }

    pub fn get_min(&self) -> f32 {
        self.t_min
    }

    pub fn get_max(&self) -> f32 {
        self.t_max
    }

    pub fn direction(&self) -> Vector3 {
        Vector3::new(self.dx, self.dy, self.dz)
    }

    pub fn is_inside(&self, t: f32) -> bool {
        (self.t_min < t) && (t < self.t_max)
    }

    pub fn point_into<'a>(&self, dest: &'a mut Point3) -> &'a mut Point3 {
        dest.x = self.ox + (self.t_max * self.dx);
        dest.y = self.oy + (self.t_max * self.dy);
        dest.z = self.oz + (self.t_max * self.dz);
        dest
    }

    pub fn dot_vec(&self, v: &Vector3) -> f32 {
        self.dx * v.x + self.dy * v.y + self.dz * v.z
    }

    pub fn dot_components(&self, vx: f32, vy: f32, vz: f32) -> f32 {
        self.dx * vx + self.dy * vy + self.dz * vz
    }

    pub fn set_max(&mut self, t: f32) {
        self.t_max = t;
    }
}
