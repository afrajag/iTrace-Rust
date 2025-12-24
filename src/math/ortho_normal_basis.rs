use super::vector3::Vector3;

#[derive(Clone, Debug)]
pub struct OrthoNormalBasis {
    u: Vector3,
    v: Vector3,
    w: Vector3,
}

impl OrthoNormalBasis {
    fn new_empty() -> Self {
        Self {
            u: Vector3::default(),
            v: Vector3::default(),
            w: Vector3::default(),
        }
    }

    pub fn flip_u(&mut self) {
        self.u.negate();
    }

    pub fn flip_v(&mut self) {
        self.v.negate();
    }

    pub fn flip_w(&mut self) {
        self.w.negate();
    }

    pub fn swap_uv(&mut self) {
        std::mem::swap(&mut self.u, &mut self.v);
    }

    pub fn swap_vw(&mut self) {
        std::mem::swap(&mut self.v, &mut self.w);
    }

    pub fn swap_wu(&mut self) {
        std::mem::swap(&mut self.w, &mut self.u);
    }

    pub fn transform_into<'a>(&self, a: &Vector3, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = a.x * self.u.x + a.y * self.v.x + a.z * self.w.x;
        dest.y = a.x * self.u.y + a.y * self.v.y + a.z * self.w.y;
        dest.z = a.x * self.u.z + a.y * self.v.z + a.z * self.w.z;
        dest
    }

    pub fn transform(&self, a: &Vector3) -> Vector3 {
        Vector3::new(
            a.x * self.u.x + a.y * self.v.x + a.z * self.w.x,
            a.x * self.u.y + a.y * self.v.y + a.z * self.w.y,
            a.x * self.u.z + a.y * self.v.z + a.z * self.w.z,
        )
    }

    pub fn untransform_into<'a>(&self, a: &Vector3, dest: &'a mut Vector3) -> &'a mut Vector3 {
        dest.x = Vector3::dot(a, &self.u);
        dest.y = Vector3::dot(a, &self.v);
        dest.z = Vector3::dot(a, &self.w);
        dest
    }

    pub fn untransform(&self, a: &Vector3) -> Vector3 {
        Vector3::new(
            Vector3::dot(a, &self.u),
            Vector3::dot(a, &self.v),
            Vector3::dot(a, &self.w),
        )
    }

    pub fn untransform_x(&self, a: &Vector3) -> f32 {
        Vector3::dot(a, &self.u)
    }

    pub fn untransform_y(&self, a: &Vector3) -> f32 {
        Vector3::dot(a, &self.v)
    }

    pub fn untransform_z(&self, a: &Vector3) -> f32 {
        Vector3::dot(a, &self.w)
    }

    pub fn make_from_w(w: &Vector3) -> Self {
        let mut onb = OrthoNormalBasis::new_empty();
        w.normalize_into(&mut onb.w);
        if onb.w.x.abs() < onb.w.y.abs() && onb.w.x.abs() < onb.w.z.abs() {
            onb.v.x = 0.0;
            onb.v.y = onb.w.z;
            onb.v.z = -onb.w.y;
        } else if onb.w.y.abs() < onb.w.z.abs() {
            onb.v.x = onb.w.z;
            onb.v.y = 0.0;
            onb.v.z = -onb.w.x;
        } else {
            onb.v.x = onb.w.y;
            onb.v.y = -onb.w.x;
            onb.v.z = 0.0;
        }
        onb.v.normalize();
        Vector3::cross(&onb.v, &onb.w, &mut onb.u);
        onb.u.normalize();
        onb
    }

    pub fn make_from_wv(w: &Vector3, v: &Vector3) -> Self {
        let mut onb = OrthoNormalBasis::new_empty();
        w.normalize_into(&mut onb.w);
        Vector3::cross(v, &onb.w, &mut onb.u).normalize();
        Vector3::cross(&onb.w, &onb.u, &mut onb.v);
        onb
    }
}
