use super::{bounding_box::BoundingBox, ortho_normal_basis::OrthoNormalBasis, point3::Point3, vector3::Vector3};

/// Affine 3D transformation matrix with implicit last row [0,0,0,1].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Matrix4 {
    pub m00: f32,
    pub m01: f32,
    pub m02: f32,
    pub m03: f32,
    pub m10: f32,
    pub m11: f32,
    pub m12: f32,
    pub m13: f32,
    pub m20: f32,
    pub m21: f32,
    pub m22: f32,
    pub m23: f32,
}

impl Matrix4 {
    pub const ZERO: Matrix4 = Matrix4 {
        m00: 0.0,
        m01: 0.0,
        m02: 0.0,
        m03: 0.0,
        m10: 0.0,
        m11: 0.0,
        m12: 0.0,
        m13: 0.0,
        m20: 0.0,
        m21: 0.0,
        m22: 0.0,
        m23: 0.0,
    };

    pub const IDENTITY: Matrix4 = Matrix4 {
        m00: 1.0,
        m01: 0.0,
        m02: 0.0,
        m03: 0.0,
        m10: 0.0,
        m11: 1.0,
        m12: 0.0,
        m13: 0.0,
        m20: 0.0,
        m21: 0.0,
        m22: 1.0,
        m23: 0.0,
    };

    pub fn new(
        m00: f32,
        m01: f32,
        m02: f32,
        m03: f32,
        m10: f32,
        m11: f32,
        m12: f32,
        m13: f32,
        m20: f32,
        m21: f32,
        m22: f32,
        m23: f32,
    ) -> Self {
        Self { m00, m01, m02, m03, m10, m11, m12, m13, m20, m21, m22, m23 }
    }

    /// Create from 16-element array given either row-major or column-major data.
    pub fn from_array(m: [f32; 16], row_major: bool) -> Result<Self, String> {
        let mut mat = Matrix4::ZERO;
        if row_major {
            mat.m00 = m[0];
            mat.m01 = m[1];
            mat.m02 = m[2];
            mat.m03 = m[3];
            mat.m10 = m[4];
            mat.m11 = m[5];
            mat.m12 = m[6];
            mat.m13 = m[7];
            mat.m20 = m[8];
            mat.m21 = m[9];
            mat.m22 = m[10];
            mat.m23 = m[11];
            if m[12] != 0.0 || m[13] != 0.0 || m[14] != 0.0 || m[15] != 1.0 {
                return Err(format!("Matrix is not affine! Bottom row is: [{:.3}, {:.3}, {:.3}, {:.3}]", m[12], m[13], m[14], m[15]));
            }
        } else {
            mat.m00 = m[0];
            mat.m01 = m[4];
            mat.m02 = m[8];
            mat.m03 = m[12];
            mat.m10 = m[1];
            mat.m11 = m[5];
            mat.m12 = m[9];
            mat.m13 = m[13];
            mat.m20 = m[2];
            mat.m21 = m[6];
            mat.m22 = m[10];
            mat.m23 = m[14];
            if m[3] != 0.0 || m[7] != 0.0 || m[11] != 0.0 || m[15] != 1.0 {
                return Err(format!("Matrix is not affine! Bottom row is: [{:.3}, {:.3}, {:.3}, {:.3}]", m[12], m[13], m[14], m[15]));
            }
        }
        Ok(mat)
    }

    pub fn is_identity(&self) -> bool {
        self == &Matrix4::IDENTITY
    }

    pub fn equals_matrix(&self, m: &Matrix4) -> bool {
        self == m
    }

    pub fn as_row_major(&self) -> [f32; 16] {
        [
            self.m00, self.m01, self.m02, self.m03, self.m10, self.m11, self.m12, self.m13, self.m20, self.m21, self.m22, self.m23, 0.0, 0.0, 0.0, 1.0,
        ]
    }

    pub fn as_col_major(&self) -> [f32; 16] {
        [
            self.m00, self.m10, self.m20, 0.0, self.m01, self.m11, self.m21, 0.0, self.m02, self.m12, self.m22, 0.0, self.m03, self.m13, self.m23, 1.0,
        ]
    }

    pub fn determinant(&self) -> f32 {
        let a0 = self.m00 * self.m11 - self.m01 * self.m10;
        let a1 = self.m00 * self.m12 - self.m02 * self.m10;
        let a3 = self.m01 * self.m12 - self.m02 * self.m11;
        a0 * self.m22 - a1 * self.m21 + a3 * self.m20
    }

    pub fn inverse(&self) -> Option<Matrix4> {
        let a0 = self.m00 * self.m11 - self.m01 * self.m10;
        let a1 = self.m00 * self.m12 - self.m02 * self.m10;
        let a3 = self.m01 * self.m12 - self.m02 * self.m11;
        let det = a0 * self.m22 - a1 * self.m21 + a3 * self.m20;
        if det.abs() < 1e-12 {
            return None;
        }
        let inv_det = 1.0 / det;
        let a2 = self.m00 * self.m13 - self.m03 * self.m10;
        let a4 = self.m01 * self.m13 - self.m03 * self.m11;
        let a5 = self.m02 * self.m13 - self.m03 * self.m12;
        Some(Matrix4 {
            m00: (self.m11 * self.m22 - self.m12 * self.m21) * inv_det,
            m10: (-self.m10 * self.m22 + self.m12 * self.m20) * inv_det,
            m20: (self.m10 * self.m21 - self.m11 * self.m20) * inv_det,
            m01: (-self.m01 * self.m22 + self.m02 * self.m21) * inv_det,
            m11: (self.m00 * self.m22 - self.m02 * self.m20) * inv_det,
            m21: (-self.m00 * self.m21 + self.m01 * self.m20) * inv_det,
            m02: a3 * inv_det,
            m12: -a1 * inv_det,
            m22: a0 * inv_det,
            m03: (-self.m21 * a5 + self.m22 * a4 - self.m23 * a3) * inv_det,
            m13: (self.m20 * a5 - self.m22 * a2 + self.m23 * a1) * inv_det,
            m23: (-self.m20 * a4 + self.m21 * a2 - self.m23 * a0) * inv_det,
        })
    }

    pub fn multiply(&self, m: &Matrix4) -> Matrix4 {
        let rm00 = self.m00 * m.m00 + self.m01 * m.m10 + self.m02 * m.m20;
        let rm01 = self.m00 * m.m01 + self.m01 * m.m11 + self.m02 * m.m21;
        let rm02 = self.m00 * m.m02 + self.m01 * m.m12 + self.m02 * m.m22;
        let rm03 = self.m00 * m.m03 + self.m01 * m.m13 + self.m02 * m.m23 + self.m03;

        let rm10 = self.m10 * m.m00 + self.m11 * m.m10 + self.m12 * m.m20;
        let rm11 = self.m10 * m.m01 + self.m11 * m.m11 + self.m12 * m.m21;
        let rm12 = self.m10 * m.m02 + self.m11 * m.m12 + self.m12 * m.m22;
        let rm13 = self.m10 * m.m03 + self.m11 * m.m13 + self.m12 * m.m23 + self.m13;

        let rm20 = self.m20 * m.m00 + self.m21 * m.m10 + self.m22 * m.m20;
        let rm21 = self.m20 * m.m01 + self.m21 * m.m11 + self.m22 * m.m21;
        let rm22 = self.m20 * m.m02 + self.m21 * m.m12 + self.m22 * m.m22;
        let rm23 = self.m20 * m.m03 + self.m21 * m.m13 + self.m22 * m.m23 + self.m23;

        Matrix4::new(rm00, rm01, rm02, rm03, rm10, rm11, rm12, rm13, rm20, rm21, rm22, rm23)
    }

    pub fn transform_bbox(&self, b: &BoundingBox) -> BoundingBox {
        if b.is_empty() {
            return BoundingBox::new_empty();
        }
        let mut rb = BoundingBox::from_point(&self.transform_p(b.minimum()));
        rb.include_point(&self.transform_p(b.maximum()));
        for i in 1..7 {
            let c = b.corner(i);
            rb.include_point(&self.transform_p(&c));
        }
        rb
    }

    pub fn transform_v(&self, v: &Vector3) -> Vector3 {
        Vector3::new(
            self.m00 * v.x + self.m01 * v.y + self.m02 * v.z,
            self.m10 * v.x + self.m11 * v.y + self.m12 * v.z,
            self.m20 * v.x + self.m21 * v.y + self.m22 * v.z,
        )
    }

    pub fn transform_transpose_v(&self, v: &Vector3) -> Vector3 {
        Vector3::new(
            self.m00 * v.x + self.m10 * v.y + self.m20 * v.z,
            self.m01 * v.x + self.m11 * v.y + self.m21 * v.z,
            self.m02 * v.x + self.m12 * v.y + self.m22 * v.z,
        )
    }

    pub fn transform_p(&self, p: &Point3) -> Point3 {
        Point3::new(
            self.m00 * p.x + self.m01 * p.y + self.m02 * p.z + self.m03,
            self.m10 * p.x + self.m11 * p.y + self.m12 * p.z + self.m13,
            self.m20 * p.x + self.m21 * p.y + self.m22 * p.z + self.m23,
        )
    }

    pub fn transform_vx(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m00 * x + self.m01 * y + self.m02 * z
    }

    pub fn transform_vy(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m10 * x + self.m11 * y + self.m12 * z
    }

    pub fn transform_vz(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m20 * x + self.m21 * y + self.m22 * z
    }

    pub fn transform_transpose_vx(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m00 * x + self.m10 * y + self.m20 * z
    }

    pub fn transform_transpose_vy(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m01 * x + self.m11 * y + self.m21 * z
    }

    pub fn transform_transpose_vz(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m02 * x + self.m12 * y + self.m22 * z
    }

    pub fn transform_px(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m00 * x + self.m01 * y + self.m02 * z + self.m03
    }

    pub fn transform_py(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m10 * x + self.m11 * y + self.m12 * z + self.m13
    }

    pub fn transform_pz(&self, x: f32, y: f32, z: f32) -> f32 {
        self.m20 * x + self.m21 * y + self.m22 * z + self.m23
    }

    pub fn translation(x: f32, y: f32, z: f32) -> Matrix4 {
        Matrix4 { m00: 1.0, m01: 0.0, m02: 0.0, m03: x, m10: 0.0, m11: 1.0, m12: 0.0, m13: y, m20: 0.0, m21: 0.0, m22: 1.0, m23: z }
    }

    pub fn rotate_x(theta: f32) -> Matrix4 {
        let s = theta.sin();
        let c = theta.cos();
        Matrix4 { m00: 1.0, m01: 0.0, m02: 0.0, m03: 0.0, m10: 0.0, m11: c, m12: -s, m13: 0.0, m20: 0.0, m21: s, m22: c, m23: 0.0 }
    }

    pub fn rotate_y(theta: f32) -> Matrix4 {
        let s = theta.sin();
        let c = theta.cos();
        Matrix4 { m00: c, m01: 0.0, m02: s, m03: 0.0, m10: 0.0, m11: 1.0, m12: 0.0, m13: 0.0, m20: -s, m21: 0.0, m22: c, m23: 0.0 }
    }

    pub fn rotate_z(theta: f32) -> Matrix4 {
        let s = theta.sin();
        let c = theta.cos();
        Matrix4 { m00: c, m01: -s, m02: 0.0, m03: 0.0, m10: s, m11: c, m12: 0.0, m13: 0.0, m20: 0.0, m21: 0.0, m22: 1.0, m23: 0.0 }
    }

    pub fn rotate(x: f32, y: f32, z: f32, theta: f32) -> Matrix4 {
        let mut nx = x;
        let mut ny = y;
        let mut nz = z;
        let inv_len = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
        nx *= inv_len;
        ny *= inv_len;
        nz *= inv_len;
        let s = theta.sin();
        let c = theta.cos();
        let t = 1.0 - c;
        let txy = t * nx * ny;
        let sz = s * nz;
        let txz = t * nx * nz;
        let sy = s * ny;
        let tyz = t * ny * nz;
        let sx = s * nx;
        Matrix4 {
            m00: t * nx * nx + c,
            m01: txy - sz,
            m02: txz + sy,
            m03: 0.0,
            m10: txy + sz,
            m11: t * ny * ny + c,
            m12: tyz - sx,
            m13: 0.0,
            m20: txz - sy,
            m21: tyz + sx,
            m22: t * nz * nz + c,
            m23: 0.0,
        }
    }

    pub fn scale_uniform(s: f32) -> Matrix4 {
        Matrix4 { m00: s, m01: 0.0, m02: 0.0, m03: 0.0, m10: 0.0, m11: s, m12: 0.0, m13: 0.0, m20: 0.0, m21: 0.0, m22: s, m23: 0.0 }
    }

    pub fn scale(sx: f32, sy: f32, sz: f32) -> Matrix4 {
        Matrix4 { m00: sx, m01: 0.0, m02: 0.0, m03: 0.0, m10: 0.0, m11: sy, m12: 0.0, m13: 0.0, m20: 0.0, m21: 0.0, m22: sz, m23: 0.0 }
    }

    pub fn from_basis(basis: &OrthoNormalBasis) -> Matrix4 {
        let u = basis.transform(&Vector3::new(1.0, 0.0, 0.0));
        let v = basis.transform(&Vector3::new(0.0, 1.0, 0.0));
        let w = basis.transform(&Vector3::new(0.0, 0.0, 1.0));
        Matrix4 {
            m00: u.x,
            m01: v.x,
            m02: w.x,
            m03: 0.0,
            m10: u.y,
            m11: v.y,
            m12: w.y,
            m13: 0.0,
            m20: u.z,
            m21: v.z,
            m22: w.z,
            m23: 0.0,
        }
    }

    pub fn look_at(eye: &Point3, target: &Point3, up: &Vector3) -> Matrix4 {
        let mut w = Vector3::default();
        Point3::sub(eye, target, &mut w);
        let m = Matrix4::from_basis(&OrthoNormalBasis::make_from_wv(&w, up));
        Matrix4::translation(eye.x, eye.y, eye.z).multiply(&m)
    }

    pub fn blend(m0: &Matrix4, m1: &Matrix4, t: f32) -> Matrix4 {
        Matrix4 {
            m00: (1.0 - t) * m0.m00 + t * m1.m00,
            m01: (1.0 - t) * m0.m01 + t * m1.m01,
            m02: (1.0 - t) * m0.m02 + t * m1.m02,
            m03: (1.0 - t) * m0.m03 + t * m1.m03,
            m10: (1.0 - t) * m0.m10 + t * m1.m10,
            m11: (1.0 - t) * m0.m11 + t * m1.m11,
            m12: (1.0 - t) * m0.m12 + t * m1.m12,
            m13: (1.0 - t) * m0.m13 + t * m1.m13,
            m20: (1.0 - t) * m0.m20 + t * m1.m20,
            m21: (1.0 - t) * m0.m21 + t * m1.m21,
            m22: (1.0 - t) * m0.m22 + t * m1.m22,
            m23: (1.0 - t) * m0.m23 + t * m1.m23,
        }
    }
}
