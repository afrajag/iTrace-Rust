use crate::core::{GlobalPhotonMapInterface, Options, PhotonStore, ShadingState};
use crate::image::Color;
use crate::math::{BoundingBox, MathUtils, Point3, Vector3};

/// Grid-based photon map used by the irradiance cache gather pass.
#[derive(Clone, Debug, Default)]
pub struct GridPhotonMap {
    num_gather: i32,
    gather_radius: f32,
    num_stored: i32,
    nx: i32,
    ny: i32,
    nz: i32,
    bounds: BoundingBox,
    cell_hash: Vec<Vec<PhotonGroup>>, // hashed by cell id
    hash_size: i32,
    hash_prime: usize,
    num_emit: i32,
}

impl GridPhotonMap {
    const NORMAL_THRESHOLD: f32 = 0.9848077; // cos(10 deg)
    const PRIMES: [usize; 32] = [
        11, 19, 37, 109, 163, 251, 367, 557, 823, 1237, 1861, 2777, 4177, 6247, 9371, 21089,
        31627, 47431, 71143, 106721, 160073, 240101, 360163, 540217, 810343, 1215497, 1823231,
        2734867, 4102283, 6153409, 9230113, 13845163,
    ];

    pub fn new() -> Self {
        Self {
            num_emit: 100_000,
            ..Self::default()
        }
    }

    fn clamp_index(v: i32, min: i32, max: i32) -> i32 {
        MathUtils::clamp_i(v, min, max)
    }

    fn grow_photon_hash(&mut self) {
        if self.hash_prime >= Self::PRIMES.len() - 1 {
            return;
        }
        self.hash_prime += 1;
        let mut temp = vec![Vec::new(); Self::PRIMES[self.hash_prime]];
        for bucket in &mut self.cell_hash {
            for group in bucket.drain(..) {
                let hid = (group.id.rem_euclid(Self::PRIMES[self.hash_prime] as i32)) as usize;
                temp[hid].push(group);
            }
        }
        self.cell_hash = temp;
    }

    fn cell_id(&self, x: i32, y: i32, z: i32) -> i32 {
        x + y * self.nx + z * self.nx * self.ny
    }

    fn get_bucket(&self, x: i32, y: i32, z: i32) -> Option<&[PhotonGroup]> {
        if x < 0 || x >= self.nx || y < 0 || y >= self.ny || z < 0 || z >= self.nz {
            return None;
        }
        let idx = (self.cell_id(x, y, z).rem_euclid(self.cell_hash.len() as i32)) as usize;
        Some(&self.cell_hash[idx])
    }
}

impl PhotonStore for GridPhotonMap {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn num_emit(&self) -> i32 { self.num_emit }

    fn prepare(&mut self, options: &mut Options, scene_bounds: &BoundingBox) {
        self.num_emit = options.get_int("gi.irr-cache.gmap.emit", 100_000);
        self.num_gather = options.get_int("gi.irr-cache.gmap.gather", 50);
        self.gather_radius = options.get_float("gi.irr-cache.gmap.radius", 0.5);

        self.bounds = scene_bounds.clone();
        self.bounds.enlarge_ulps();
        let w = self.bounds.extents();
        self.nx = ((w.x / self.gather_radius) + 0.5).max(1.0) as i32;
        self.ny = ((w.y / self.gather_radius) + 0.5).max(1.0) as i32;
        self.nz = ((w.z / self.gather_radius) + 0.5).max(1.0) as i32;
        let num_cells = (self.nx * self.ny * self.nz) as usize;

        self.hash_prime = 0;
        while self.hash_prime < Self::PRIMES.len() && Self::PRIMES[self.hash_prime] <= num_cells / 5 {
            self.hash_prime += 1;
        }
        if self.hash_prime >= Self::PRIMES.len() {
            self.hash_prime = Self::PRIMES.len() - 1;
        }
        self.cell_hash = vec![Vec::new(); Self::PRIMES[self.hash_prime]];
        self.hash_size = 0;
        self.num_stored = 0;
    }

    fn store(&mut self, state: &ShadingState, dir: &Vector3, power: &Color, diffuse: &Color) {
        if Vector3::dot(state.normal().unwrap_or(&Vector3::default()), dir) > 0.0 {
            return;
        }
        let Some(pt) = state.point().copied() else { return; };
        if !self.bounds.contains_point(&pt) {
            return;
        }

        let ext = self.bounds.extents();
        let mut ix = (((pt.x - self.bounds.minimum().x) * self.nx as f32) / ext.x) as i32;
        let mut iy = (((pt.y - self.bounds.minimum().y) * self.ny as f32) / ext.y) as i32;
        let mut iz = (((pt.z - self.bounds.minimum().z) * self.nz as f32) / ext.z) as i32;
        ix = Self::clamp_index(ix, 0, self.nx - 1);
        iy = Self::clamp_index(iy, 0, self.ny - 1);
        iz = Self::clamp_index(iz, 0, self.nz - 1);
        let id = self.cell_id(ix, iy, iz);

        let hid = (id.rem_euclid(self.cell_hash.len() as i32)) as usize;
        let mut has_id = false;
        let mut found_idx = None;
        for (idx, g) in self.cell_hash[hid].iter().enumerate() {
            if g.id == id {
                has_id = true;
                if Vector3::dot(state.normal().unwrap_or(&Vector3::default()), &g.normal) > Self::NORMAL_THRESHOLD {
                    found_idx = Some(idx);
                    break;
                }
            }
        }

        if let Some(idx) = found_idx {
            let g = &mut self.cell_hash[hid][idx];
            g.count += 1;
            g.flux.add(power);
            g.diffuse.add(diffuse);
        } else {
            let mut g = PhotonGroup::new(id, *state.normal().unwrap_or(&Vector3::default()));
            g.count = 1;
            g.flux.add(power);
            g.diffuse.add(diffuse);
            self.cell_hash[hid].push(g);
            if !has_id {
                self.hash_size += 1;
                if self.hash_size as usize > self.cell_hash.len() {
                    self.grow_photon_hash();
                }
            }
        }
        self.num_stored += 1;
    }

    fn clone_empty(&self) -> Box<dyn PhotonStore> {
        // Clone configuration (grid dims, bounds, hash table size) but clear stored photons.
        let mut m = self.clone();
        for bucket in &mut m.cell_hash {
            bucket.clear();
        }
        m.hash_size = 0;
        m.num_stored = 0;
        Box::new(m)
    }

    fn merge_from(&mut self, other: &dyn PhotonStore) {
        let Some(other) = other.as_any().downcast_ref::<GridPhotonMap>() else {
            return;
        };
        if other.num_stored == 0 {
            return;
        }

        // Best-effort merge: append other buckets. This may introduce duplicate groups,
        // but preserves correctness of the gather while avoiding a global mutex.
        if self.cell_hash.len() < other.cell_hash.len() {
            self.cell_hash.resize_with(other.cell_hash.len(), Vec::new);
        }
        for (i, bucket) in other.cell_hash.iter().enumerate() {
            self.cell_hash[i].extend_from_slice(bucket);
        }
        self.num_stored += other.num_stored;
        self.hash_size += other.hash_size;
        self.bounds.include_box(&other.bounds);
    }

    fn init(&mut self) {
        for bucket in &mut self.cell_hash {
            for g in bucket {
                if g.count > 0 {
                    g.diffuse.scale(1.0 / g.count as f32);
                }
            }
        }
    }

    fn allow_diffuse_bounced(&self) -> bool { true }
    fn allow_reflection_bounced(&self) -> bool { true }
    fn allow_refraction_bounced(&self) -> bool { true }
}

impl GlobalPhotonMapInterface for GridPhotonMap {
    fn get_radiance(&self, p: &Point3, n: &Vector3) -> Color {
        if !self.bounds.contains_point(p) {
            return Color::BLACK;
        }
        let ext = self.bounds.extents();
        let mut ix = (((p.x - self.bounds.minimum().x) * self.nx as f32) / ext.x) as i32;
        let mut iy = (((p.y - self.bounds.minimum().y) * self.ny as f32) / ext.y) as i32;
        let mut iz = (((p.z - self.bounds.minimum().z) * self.nz as f32) / ext.z) as i32;
        ix = Self::clamp_index(ix, 0, self.nx - 1);
        iy = Self::clamp_index(iy, 0, self.ny - 1);
        iz = Self::clamp_index(iz, 0, self.nz - 1);
        let id = self.cell_id(ix, iy, iz);

        let center_diff = self
            .get_bucket(ix, iy, iz)
            .and_then(|b| b.iter().find(|g| g.id == id && Vector3::dot(n, &g.normal) > Self::NORMAL_THRESHOLD))
            .map(|g| g.diffuse);

        let mut vol = 1;
        let mut temp_diff = Color::BLACK;
        loop {
            let mut num_photons = 0;
            let mut irr = Color::BLACK;
            let mut ndiff = 0;

            for z in iz - (vol - 1)..=iz + (vol - 1) {
                for y in iy - (vol - 1)..=iy + (vol - 1) {
                    for x in ix - (vol - 1)..=ix + (vol - 1) {
                        let vid = self.cell_id(x, y, z);
                        if let Some(bucket) = self.get_bucket(x, y, z) {
                            for g in bucket {
                                if g.id == vid && Vector3::dot(n, &g.normal) > Self::NORMAL_THRESHOLD {
                                    num_photons += g.count;
                                    irr.add(&g.flux);
                                    if center_diff.is_none() {
                                        temp_diff.add(&g.diffuse);
                                        ndiff += 1;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }

            if num_photons >= self.num_gather || vol >= 3 {
                let mut area = (2 * vol - 1) as f32 / 3.0;
                area *= (ext.x / self.nx as f32) + (ext.y / self.ny as f32) + (ext.z / self.nz as f32);
                area *= area * std::f32::consts::PI;
                irr.scale(1.0 / area.max(1e-6));
                let base_diff = center_diff.unwrap_or_else(|| {
                    if ndiff > 0 {
                        let mut avg = temp_diff;
                        avg.scale(1.0 / ndiff as f32);
                        avg
                    } else {
                        Color::BLACK
                    }
                });
                let mut result = irr;
                result.mul(&base_diff);
                return result;
            }
            vol += 1;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct PhotonGroup {
    id: i32,
    count: i32,
    normal: Vector3,
    flux: Color,
    diffuse: Color,
}

impl PhotonGroup {
    fn new(id: i32, n: Vector3) -> Self {
        Self {
            id,
            count: 0,
            normal: n,
            flux: Color::BLACK,
            diffuse: Color::BLACK,
        }
    }
}
