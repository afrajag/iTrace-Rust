use super::{matrix4::Matrix4, math_utils::MathUtils};

#[derive(Clone, Debug)]
pub struct MovingMatrix4 {
    transforms: Vec<Matrix4>,
    t0: f32,
    t1: f32,
    inv: f32,
}

impl MovingMatrix4 {
    pub fn new_static(m: Matrix4) -> Self {
        Self {
            transforms: vec![m],
            t0: 0.0,
            t1: 0.0,
            inv: 1.0,
        }
    }

    fn new_with(n: usize, t0: f32, t1: f32, inv: f32) -> Self {
        Self {
            transforms: vec![Matrix4::ZERO; n],
            t0,
            t1,
            inv,
        }
    }

    pub fn set_steps(&mut self, n: usize) {
        if self.transforms.len() != n {
            self.transforms = vec![Matrix4::ZERO; n];
            if self.t0 < self.t1 {
                self.inv = (self.transforms.len() as f32 - 1.0) / (self.t1 - self.t0);
            } else {
                self.inv = 1.0;
            }
        }
    }

    pub fn update_data(&mut self, i: usize, m: Matrix4) {
        self.transforms[i] = m;
    }

    pub fn data(&self, i: usize) -> Matrix4 {
        self.transforms[i]
    }

    pub fn num_segments(&self) -> usize {
        self.transforms.len()
    }

    pub fn update_times(&mut self, t0: f32, t1: f32) {
        self.t0 = t0;
        self.t1 = t1;
        if t0 < t1 {
            self.inv = (self.transforms.len() as f32 - 1.0) / (t1 - t0);
        } else {
            self.inv = 1.0;
        }
    }

    pub fn inverse(&self) -> Option<MovingMatrix4> {
        let mut mi = MovingMatrix4::new_with(self.transforms.len(), self.t0, self.t1, self.inv);
        for (idx, m) in self.transforms.iter().enumerate() {
            if let Some(inv) = m.inverse() {
                mi.transforms[idx] = inv;
            } else {
                return None;
            }
        }
        Some(mi)
    }

    pub fn sample(&self, time: f32) -> Matrix4 {
        if self.transforms.len() == 1 || self.t0 >= self.t1 {
            self.transforms[0]
        } else {
            let nt = (MathUtils::clamp_f(time, self.t0, self.t1) - self.t0) * self.inv;
            let idx0 = nt as usize;
            let idx1 = (idx0 + 1).min(self.transforms.len() - 1);
            Matrix4::blend(&self.transforms[idx0], &self.transforms[idx1], nt - idx0 as f32)
        }
    }
}
