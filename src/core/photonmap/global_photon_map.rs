use crate::core::{GlobalPhotonMapInterface, Options, PhotonStore, ShadingState};
use crate::image::Color;
use crate::math::{BoundingBox, Point3, Vector3};

/// Global photon map using a balanced kd-tree.
pub struct GlobalPhotonMap {
    photons: Vec<Photon>,
    stored: usize,
    half_stored: usize,
    log2n: usize,
    gather_num: i32,
    gather_radius: f32,
    filter_value: f32,
    max_power: f32,
    max_radius: f32,
    num_emit: i32,
    bounds: BoundingBox,
}

impl Default for GlobalPhotonMap {
    fn default() -> Self {
        Self {
            photons: Vec::new(),
            stored: 0,
            half_stored: 0,
            log2n: 0,
            gather_num: 50,
            gather_radius: 0.5,
            filter_value: 1.1,
            max_power: 0.0,
            max_radius: 0.0,
            num_emit: 50_000,
            bounds: BoundingBox::new_empty(),
        }
    }
}

impl GlobalPhotonMap {
    pub fn new() -> Self { Self::default() }

    fn balance(&mut self) {
        if self.stored == 0 { return; }
        let mut temp = vec![Photon::default(); self.stored + 1];
        let photons_copy = std::mem::take(&mut self.photons);
        self.balance_segment(&photons_copy, &mut temp, 1, 1, self.stored);
        self.photons = temp;
        self.half_stored = self.stored / 2;
        self.log2n = (self.stored as f32).log2().ceil() as usize;
    }

    fn balance_segment(&self, src: &[Photon], dst: &mut [Photon], index: usize, start: usize, end: usize) {
        let mut median = 1;
        while 4 * median <= end - start + 1 { median += median; }
        if 3 * median <= end - start + 1 { median += median; median += start - 1; }
        else { median = end - median + 1; }

        let mut axis = Photon::SPLIT_Z;
        let ext = self.bounds.extents();
        if ext.x > ext.y && ext.x > ext.z { axis = Photon::SPLIT_X; }
        else if ext.y > ext.z { axis = Photon::SPLIT_Y; }

        let mut left = start;
        let mut right = end;
        let mut photons = src.to_vec();
        while right > left {
            let v = photons[right].coord(axis);
            let mut i = left;
            let mut j = right - 1;
            loop {
                while photons[i].coord(axis) < v { i += 1; }
                while photons[j].coord(axis) > v && j > left { j -= 1; }
                if i >= j { break; }
                photons.swap(i, j);
            }
            photons.swap(i, right);
            if i >= median { right = i - 1; }
            if i <= median { left = i + 1; }
        }

        dst[index] = photons[median].clone();
        dst[index].set_split(axis);

        if median > start {
            if start < median - 1 {
                self.balance_segment(&photons, dst, 2 * index, start, median - 1);
            } else {
                dst[2 * index] = photons[start].clone();
            }
        }

        if median < end {
            if median + 1 < end {
                self.balance_segment(&photons, dst, 2 * index + 1, median + 1, end);
            } else {
                dst[2 * index + 1] = photons[end].clone();
            }
        }
    }

    fn locate_photons(&self, np: &mut NearestPhotons) {
        if self.photons.len() <= 1 { return; }
        let mut dist1d2 = vec![0.0f32; self.log2n + 1];
        let mut chosen = vec![0usize; self.log2n + 1];
        let mut i = 1usize;
        let mut level = 0usize;
        let mut came_from;
        loop {
            while i < self.half_stored {
                let dist1d = self.photons[i].dist1(np.px, np.py, np.pz);
                dist1d2[level] = dist1d * dist1d;
                i += i;
                if dist1d > 0.0 { i += 1; }
                chosen[level] = i;
                level += 1;
            }
            np.check_add(&self.photons[i]);
            loop {
                came_from = i;
                i >>= 1;
                if level == 0 { return; }
                level -= 1;
                if !(dist1d2[level] >= np.dist2[0] || came_from != chosen[level]) { break; }
            }
            np.check_add(&self.photons[i]);
            i = chosen[level] ^ 1;
            level += 1;
        }
    }
}

impl PhotonStore for GlobalPhotonMap {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn num_emit(&self) -> i32 { self.num_emit }

    fn prepare(&mut self, options: &mut Options, _scene_bounds: &BoundingBox) {
        self.num_emit = options.get_int("gi.global.emit", 50_000);
        self.gather_num = options.get_int("gi.global.gather", 50);
        self.gather_radius = options.get_float("gi.global.radius", 0.5);
        self.filter_value = options.get_float("gi.global.filter", 1.1);
        self.photons.clear();
        self.photons.push(Photon::default());
        self.stored = 0;
        self.half_stored = 0;
        self.bounds = BoundingBox::new_empty();
        self.max_power = 0.0;
        self.max_radius = 0.0;
    }

    fn store(&mut self, state: &ShadingState, dir: &Vector3, power: &Color, _diffuse: &Color) {
        if state.diffuse_depth() < 0 { return; }
        if let Some(pt) = state.point() {
            let p = Photon::new(pt, dir, power);
            self.stored += 1;
            self.photons.push(p.clone());
            self.bounds.include_point(&Point3::new(p.x, p.y, p.z));
            self.max_power = self.max_power.max(power.max());
        }
    }

    fn clone_empty(&self) -> Box<dyn PhotonStore> {
        // Keep configuration but start with an empty photon list.
        let mut m = GlobalPhotonMap::default();
        m.num_emit = self.num_emit;
        m.gather_num = self.gather_num;
        m.gather_radius = self.gather_radius;
        m.max_power = 0.0;
        m.bounds = BoundingBox::new_empty();
        m.photons.clear();
        m.photons.push(Photon::default());
        m.stored = 0;
        Box::new(m)
    }

    fn merge_from(&mut self, other: &dyn PhotonStore) {
        let Some(other) = other.as_any().downcast_ref::<GlobalPhotonMap>() else {
            return;
        };
        if other.stored == 0 {
            return;
        }

        let other_photons = other.photons.get(1..).unwrap_or(&[]);
        self.photons.reserve(other_photons.len());
        self.photons.extend_from_slice(other_photons);
        self.stored += other.stored;
        self.max_power = self.max_power.max(other.max_power);
        self.bounds.include_box(&other.bounds);
    }

    fn init(&mut self) {
        self.balance();
        self.max_radius = 1.4 * (self.max_power * self.gather_num as f32).sqrt();
        if self.gather_radius > self.max_radius {
            self.gather_radius = self.max_radius;
        }
    }

    fn allow_diffuse_bounced(&self) -> bool { true }
    fn allow_reflection_bounced(&self) -> bool { true }
    fn allow_refraction_bounced(&self) -> bool { true }
}

impl GlobalPhotonMapInterface for GlobalPhotonMap {
    fn get_radiance(&self, p: &Point3, n: &Vector3) -> Color {
        if self.stored == 0 { return Color::BLACK; }
        let mut np = NearestPhotons::new(p, self.gather_num as usize, self.gather_radius * self.gather_radius);
        self.locate_photons(&mut np);
        if np.found < 8 { return Color::BLACK; }

        let mut irrad = Color::BLACK;
        let mut disp = Vector3::default();
        let max_n_dist = np.dist2[0] * 0.05;
        let inv_area = 1.0 / (std::f32::consts::PI * np.dist2[0]);
        let f2r2 = 1.0 / (self.filter_value * self.filter_value * np.dist2[0]);
        let f_inv = 1.0 / (1.0 - 2.0 / (3.0 * self.filter_value));

        for i in 1..=np.found {
            let phot = &np.index[i];
            let pdir = Vector3::decode(phot.dir);
            let cos = -Vector3::dot(&pdir, n);
            if cos > 0.001 {
                let ppos = Point3::new(phot.x, phot.y, phot.z);
                Point3::sub(&ppos, p, &mut disp);
                let pcos = Vector3::dot(&disp, n);
                if pcos.abs() < max_n_dist {
                    let mut c = Color::default();
                    c.set_rgbe(phot.power);
                    c.scale(inv_area / cos);
                    c.scale((1.0 - (np.dist2[i] * f2r2).sqrt()) * f_inv);
                    irrad.add(&c);
                }
            }
        }
        irrad
    }
}

#[derive(Clone, Debug, Default)]
struct Photon {
    x: f32,
    y: f32,
    z: f32,
    dir: i16,
    power: i32,
    flags: i32,
}

impl Photon {
    const SPLIT_X: i32 = 0;
    const SPLIT_Y: i32 = 1;
    const SPLIT_Z: i32 = 2;
    const SPLIT_MASK: i32 = 3;

    fn new(p: &Point3, dir: &Vector3, power: &Color) -> Self {
        Self {
            x: p.x,
            y: p.y,
            z: p.z,
            dir: dir.encode(),
            power: power.to_rgbe_packed(),
            flags: Self::SPLIT_X,
        }
    }

    fn set_split(&mut self, axis: i32) {
        self.flags &= !Self::SPLIT_MASK;
        self.flags |= axis;
    }

    fn coord(&self, axis: i32) -> f32 {
        match axis {
            Self::SPLIT_X => self.x,
            Self::SPLIT_Y => self.y,
            _ => self.z,
        }
    }

    fn dist1(&self, px: f32, py: f32, pz: f32) -> f32 {
        match self.flags & Self::SPLIT_MASK {
            Self::SPLIT_X => px - self.x,
            Self::SPLIT_Y => py - self.y,
            _ => pz - self.z,
        }
    }

    fn dist2(&self, px: f32, py: f32, pz: f32) -> f32 {
        let dx = self.x - px;
        let dy = self.y - py;
        let dz = self.z - pz;
        dx * dx + dy * dy + dz * dz
    }
}

struct NearestPhotons {
    found: usize,
    max: usize,
    got_heap: bool,
    px: f32,
    py: f32,
    pz: f32,
    dist2: Vec<f32>,
    index: Vec<Photon>,
}

impl NearestPhotons {
    fn new(p: &Point3, max: usize, max_dist2: f32) -> Self {
        let mut dist2 = vec![0.0f32; max + 1];
        dist2[0] = max_dist2;
        Self {
            found: 0,
            max,
            got_heap: false,
            px: p.x,
            py: p.y,
            pz: p.z,
            dist2,
            index: vec![Photon::default(); max + 1],
        }
    }

    fn check_add(&mut self, p: &Photon) {
        let fdist2 = p.dist2(self.px, self.py, self.pz);
        if fdist2 >= self.dist2[0] { return; }
        if self.found < self.max {
            self.found += 1;
            self.dist2[self.found] = fdist2;
            self.index[self.found] = p.clone();
            return;
        }
        if !self.got_heap {
            let half = self.found / 2;
            for k in (1..=half).rev() { self.down_heap(k); }
            self.got_heap = true;
        }
        let mut parent = 1usize;
        let mut j = 2usize;
        while j <= self.found {
            if j < self.found && self.dist2[j] < self.dist2[j + 1] { j += 1; }
            if fdist2 > self.dist2[j] { break; }
            self.dist2[parent] = self.dist2[j];
            self.index[parent] = self.index[j].clone();
            parent = j;
            j <<= 1;
        }
        self.dist2[parent] = fdist2;
        self.index[parent] = p.clone();
        self.dist2[0] = self.dist2[1];
    }

    fn down_heap(&mut self, mut k: usize) {
        let dist = self.dist2[k];
        let photon = self.index[k].clone();
        let half_found = self.found / 2;
        while k <= half_found {
            let mut j = k << 1;
            if j < self.found && self.dist2[j] < self.dist2[j + 1] { j += 1; }
            if dist >= self.dist2[j] { break; }
            self.dist2[k] = self.dist2[j];
            self.index[k] = self.index[j].clone();
            k = j;
        }
        self.dist2[k] = dist;
        self.index[k] = photon;
    }
}
