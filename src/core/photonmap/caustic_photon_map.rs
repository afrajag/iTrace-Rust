use crate::core::{CausticPhotonMapInterface, Options, PhotonStore, ShadingState};
use crate::core::light_sample::LightSample;
use crate::core::ray::Ray;
use crate::image::Color;
use crate::math::{BoundingBox, Point3, Vector3};
use crate::system::{Module, UI};

/// Caustic photon map using a balanced kd-tree, ported from Java.
pub struct CausticPhotonMap {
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

impl Default for CausticPhotonMap {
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
            num_emit: 10_000,
            bounds: BoundingBox::new_empty(),
        }
    }
}

impl CausticPhotonMap {
    pub fn new() -> Self {
        Self::default()
    }

    fn balance(&mut self) {
        if self.stored == 0 {
            return;
        }
        // 1-based indexing like Java: reserve slot 0
        let mut temp = vec![Photon::default(); self.stored + 1];
        let mut photons = std::mem::take(&mut self.photons);
        // Java mutates a bounding box during recursion to decide split axes.
        // Use a local copy so we don't disturb the stored bounds value.
        let mut bounds = self.bounds.clone();
        self.balance_segment(&mut photons, &mut temp, &mut bounds, 1, 1, self.stored);
        self.photons = temp;
        self.half_stored = self.stored / 2;
        self.log2n = (self.stored as f32).log2().ceil() as usize;
    }

    fn balance_segment(
        &self,
        photons: &mut [Photon],
        dst: &mut [Photon],
        bounds: &mut BoundingBox,
        index: usize,
        start: usize,
        end: usize,
    ) {
        let mut median = 1;
        while 4 * median <= end - start + 1 {
            median += median;
        }
        if 3 * median <= end - start + 1 {
            median += median;
            median += start - 1;
        } else {
            median = end - median + 1;
        }

        // Choose split axis based on current bounds extents (Java behavior).
        let ext = bounds.extents();
        let mut axis = Photon::SPLIT_Z;
        if ext.x > ext.y && ext.x > ext.z {
            axis = Photon::SPLIT_X;
        } else if ext.y > ext.z {
            axis = Photon::SPLIT_Y;
        }

        // Java's in-place median partitioning.
        let mut left = start;
        let mut right = end;
        while right > left {
            let v = photons[right].coord(axis);

            let mut i = left.saturating_sub(1);
            let mut j = right;
            loop {
                loop {
                    i += 1;
                    if photons[i].coord(axis) >= v {
                        break;
                    }
                }
                loop {
                    j = j.saturating_sub(1);
                    if j <= left {
                        break;
                    }
                    if photons[j].coord(axis) <= v {
                        break;
                    }
                }
                if i >= j {
                    break;
                }
                photons.swap(i, j);
            }
            photons.swap(i, right);
            if i >= median {
                if i == 0 { break; }
                right = i - 1;
            }
            if i <= median {
                left = i + 1;
            }
        }

        dst[index] = photons[median];
        dst[index].set_split(axis);

        if median > start {
            if start < median - 1 {
                let split = dst[index].coord(axis);
                match axis {
                    Photon::SPLIT_X => {
                        let tmp = bounds.maximum().x;
                        bounds.maximum_mut().x = split;
                        self.balance_segment(photons, dst, bounds, 2 * index, start, median - 1);
                        bounds.maximum_mut().x = tmp;
                    }
                    Photon::SPLIT_Y => {
                        let tmp = bounds.maximum().y;
                        bounds.maximum_mut().y = split;
                        self.balance_segment(photons, dst, bounds, 2 * index, start, median - 1);
                        bounds.maximum_mut().y = tmp;
                    }
                    _ => {
                        let tmp = bounds.maximum().z;
                        bounds.maximum_mut().z = split;
                        self.balance_segment(photons, dst, bounds, 2 * index, start, median - 1);
                        bounds.maximum_mut().z = tmp;
                    }
                }
            } else {
                dst[2 * index] = photons[start];
            }
        }

        if median < end {
            if median + 1 < end {
                let split = dst[index].coord(axis);
                match axis {
                    Photon::SPLIT_X => {
                        let tmp = bounds.minimum().x;
                        bounds.minimum_mut().x = split;
                        self.balance_segment(photons, dst, bounds, 2 * index + 1, median + 1, end);
                        bounds.minimum_mut().x = tmp;
                    }
                    Photon::SPLIT_Y => {
                        let tmp = bounds.minimum().y;
                        bounds.minimum_mut().y = split;
                        self.balance_segment(photons, dst, bounds, 2 * index + 1, median + 1, end);
                        bounds.minimum_mut().y = tmp;
                    }
                    _ => {
                        let tmp = bounds.minimum().z;
                        bounds.minimum_mut().z = split;
                        self.balance_segment(photons, dst, bounds, 2 * index + 1, median + 1, end);
                        bounds.minimum_mut().z = tmp;
                    }
                }
            } else {
                dst[2 * index + 1] = photons[end];
            }
        }
    }

    fn locate_photons(&self, np: &mut NearestPhotons) {
        if self.photons.len() <= 1 { return; }

        // Hot path: this is called for (potentially) every shaded point.
        // Avoid heap allocations by using stack storage for typical photon counts.
        // log2n is ~<= 32 even for billions of photons.
        const STACK_MAX: usize = 64;
        let use_stack = self.log2n + 1 <= STACK_MAX;
        let mut dist1d2_stack = [0.0f32; STACK_MAX];
        let mut chosen_stack = [0usize; STACK_MAX];
        let mut dist1d2_heap: Vec<f32>;
        let mut chosen_heap: Vec<usize>;
        let (dist1d2, chosen): (&mut [f32], &mut [usize]) = if use_stack {
            (&mut dist1d2_stack[..self.log2n + 1], &mut chosen_stack[..self.log2n + 1])
        } else {
            dist1d2_heap = vec![0.0f32; self.log2n + 1];
            chosen_heap = vec![0usize; self.log2n + 1];
            (&mut dist1d2_heap[..], &mut chosen_heap[..])
        };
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
                if !(dist1d2[level] >= np.max_dist2() || came_from != chosen[level]) {
                    break;
                }
            }
            np.check_add(&self.photons[i]);
            i = chosen[level] ^ 1;
            level += 1;
        }
    }
}

impl PhotonStore for CausticPhotonMap {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn num_emit(&self) -> i32 { self.num_emit }

    fn prepare(&mut self, options: &mut Options, _scene_bounds: &BoundingBox) {
        self.num_emit = options.get_int("caustics.emit", 10_000);
        self.gather_num = options.get_int("caustics.gather", 50);
        // Respect the scene-provided gather radius.
        // (The "recommended" radius is reported in init(), but we shouldn't override the user's value.)
        self.gather_radius = options.get_float("caustics.radius", 0.5);
        self.filter_value = options.get_float("caustics.filter", 1.1);
        self.photons.clear();
        self.photons.push(Photon::default()); // slot 0 unused
        self.stored = 0;
        self.half_stored = 0;
        self.bounds = BoundingBox::new_empty();
        self.max_power = 0.0;
        self.max_radius = 0.0;
    }

    fn store(&mut self, state: &ShadingState, dir: &Vector3, power: &Color, _diffuse: &Color) {
        if state.diffuse_depth() != 0 { return; }
        if !(state.reflection_depth() > 0 || state.refraction_depth() > 0) { return; }
        if let Some(pt) = state.point() {
            let p = Photon::new(pt, dir, power);
            self.stored += 1;
            self.photons.push(p);
            self.bounds.include_point(&Point3::new(p.x, p.y, p.z));
            self.max_power = self.max_power.max(power.max());
            if self.stored <= 5 {
                UI::print_detailed(Module::LIGHT, format!(
                    "Stored caustic photon #{} depth refl={} refr={} p=({}, {}, {}) power_max {:.3}",
                    self.stored,
                    state.reflection_depth(),
                    state.refraction_depth(),
                    p.x,
                    p.y,
                    p.z,
                    self.max_power,
                ));
            }
        }
    }

    fn clone_empty(&self) -> Box<dyn PhotonStore> {
        let mut m = CausticPhotonMap::default();
        m.num_emit = self.num_emit;
        m.gather_num = self.gather_num;
        m.gather_radius = self.gather_radius;
        m.filter_value = self.filter_value;
        m.photons.clear();
        m.photons.push(Photon::default());
        m.stored = 0;
        m.half_stored = 0;
        m.bounds = BoundingBox::new_empty();
        m.max_power = 0.0;
        m.max_radius = 0.0;
        Box::new(m)
    }

    fn merge_from(&mut self, other: &dyn PhotonStore) {
        let Some(other) = other.as_any().downcast_ref::<CausticPhotonMap>() else {
            return;
        };
        if other.stored == 0 {
            return;
        }

        // Skip slot 0 (unused sentinel).
        let other_photons = other.photons.get(1..).unwrap_or(&[]);
        self.photons.reserve(other_photons.len());
        self.photons.extend_from_slice(other_photons);
        self.stored += other.stored;
        self.max_power = self.max_power.max(other.max_power);
        self.bounds.include_box(&other.bounds);
    }

    fn init(&mut self) {
        self.balance();
        // Compute a maximum recommended radius, and clamp
        // the user-provided radius down if it exceeds it.
        self.max_radius = 1.4 * (self.max_power * self.gather_num as f32).sqrt();
        UI::print_info(Module::LIGHT, format!(
            "Caustic map: stored={} emit={} radius={} (max {:.3})",
            self.stored,
            self.num_emit,
            self.gather_radius,
            self.max_radius,
        ));
        if self.gather_radius > self.max_radius {
            self.gather_radius = self.max_radius;
        }
    }

    fn allow_diffuse_bounced(&self) -> bool { false }
    fn allow_reflection_bounced(&self) -> bool { true }
    fn allow_refraction_bounced(&self) -> bool { true }
}

impl CausticPhotonMapInterface for CausticPhotonMap {
    fn get_samples(&self, state: &mut ShadingState) {
        if self.stored == 0 { return; }
        let Some(pt) = state.point().copied() else { return; };
        let Some(n) = state.normal().copied() else { return; };
        let mut np = NearestPhotons::new(&pt, self.gather_num as usize, self.gather_radius * self.gather_radius);
        self.locate_photons(&mut np);
        // Reject low-photon estimates to avoid high-variance fireflies.
        if np.found < 8 { return; }

        let inv_area = 1.0 / (std::f32::consts::PI * np.max_dist2());
        // maxNDist is a linear distance along the normal, not squared.
        let max_n_dist = np.max_dist2() * 0.05;
        let f2r2 = 1.0 / (self.filter_value * self.filter_value * np.max_dist2());
        let f_inv = 1.0 / (1.0 - 2.0 / (3.0 * self.filter_value));

        for i in 1..=np.found {
            let phot = np.photon_at(i);
            let pdir = Vector3::decode(phot.dir);
            let cos = -Vector3::dot(&pdir, &n);
            if cos > 0.001 {
                let ppos = Point3::new(phot.x, phot.y, phot.z);
                let mut pvec = Vector3::default();
                Point3::sub(&ppos, &pt, &mut pvec);
                let pcos = Vector3::dot(&pvec, &n);
                if pcos < max_n_dist && pcos > -max_n_dist {
                    let mut sample = LightSample::new();
                    let mut neg_dir = pdir;
                    neg_dir.negate();
                    sample.set_shadow_ray(Ray::from_point_dir(&pt, &neg_dir));
                    let mut radiance = Color::default();
                    radiance.set_rgbe(phot.power);
                    radiance.scale(inv_area / cos);
                    let filter = (1.0 - (np.dist2_at(i) * f2r2).sqrt()) * f_inv;
                    radiance.scale(filter);
                    sample.set_radiance(radiance, Color::BLACK);
                    state.add_sample(sample);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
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
    use_heap: bool,
    dist2_stack: [f32; NearestPhotons::STACK_MAX + 1],
    index_stack: [Photon; NearestPhotons::STACK_MAX + 1],
    dist2_heap: Vec<f32>,
    index_heap: Vec<Photon>,
}

impl NearestPhotons {
    const STACK_MAX: usize = 64;

    fn new(p: &Point3, max: usize, max_dist2: f32) -> Self {
        let use_heap = max > Self::STACK_MAX;
        let mut np = Self {
            found: 0,
            max,
            got_heap: false,
            px: p.x,
            py: p.y,
            pz: p.z,
            use_heap,
            dist2_stack: [0.0f32; Self::STACK_MAX + 1],
            index_stack: [Photon::default(); Self::STACK_MAX + 1],
            dist2_heap: Vec::new(),
            index_heap: Vec::new(),
        };
        if use_heap {
            np.dist2_heap.resize(max + 1, 0.0);
            np.index_heap.resize(max + 1, Photon::default());
            np.dist2_heap[0] = max_dist2;
        } else {
            np.dist2_stack[0] = max_dist2;
        }
        np
    }

    #[inline]
    fn buffers_mut(&mut self) -> (&mut [f32], &mut [Photon]) {
        if self.use_heap {
            (self.dist2_heap.as_mut_slice(), self.index_heap.as_mut_slice())
        } else {
            (
                &mut self.dist2_stack[..self.max + 1],
                &mut self.index_stack[..self.max + 1],
            )
        }
    }

    #[inline]
    fn buffers(&self) -> (&[f32], &[Photon]) {
        if self.use_heap {
            (self.dist2_heap.as_slice(), self.index_heap.as_slice())
        } else {
            (&self.dist2_stack[..self.max + 1], &self.index_stack[..self.max + 1])
        }
    }

    #[inline]
    fn max_dist2(&self) -> f32 {
        self.buffers().0[0]
    }

    #[inline]
    fn dist2_at(&self, i: usize) -> f32 {
        self.buffers().0[i]
    }

    #[inline]
    fn photon_at(&self, i: usize) -> Photon {
        self.buffers().1[i]
    }

    fn check_add(&mut self, p: &Photon) {
        let fdist2 = p.dist2(self.px, self.py, self.pz);
        if fdist2 >= self.max_dist2() {
            return;
        }
        if self.found < self.max {
            self.found += 1;
            let insert = self.found;
            let (dist2, index) = self.buffers_mut();
            dist2[insert] = fdist2;
            index[insert] = *p;
            return;
        }
        if !self.got_heap {
            let half = self.found / 2;
            for k in (1..=half).rev() {
                self.down_heap(k);
            }
            self.got_heap = true;
        }
        let mut parent = 1usize;
        let mut j = 2usize;
        let found = self.found;
        {
            let (dist2, index) = self.buffers_mut();
            while j <= found {
                if j < found && dist2[j] < dist2[j + 1] { j += 1; }
                if fdist2 > dist2[j] { break; }
                dist2[parent] = dist2[j];
                index[parent] = index[j];
                parent = j;
                j <<= 1;
            }
            dist2[parent] = fdist2;
            index[parent] = *p;
            dist2[0] = dist2[1];
        }
    }

    fn down_heap(&mut self, mut k: usize) {
        let found = self.found;
        let half_found = found / 2;
        let (dist2, index) = self.buffers_mut();
        let dist = dist2[k];
        let photon = index[k];
        while k <= half_found {
            let mut j = k << 1;
            if j < found && dist2[j] < dist2[j + 1] { j += 1; }
            if dist >= dist2[j] { break; }
            dist2[k] = dist2[j];
            index[k] = index[j];
            k = j;
        }
        dist2[k] = dist;
        index[k] = photon;
    }
}
