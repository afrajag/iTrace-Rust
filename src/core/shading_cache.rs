use std::sync::Arc;

use crate::core::{Shader, ShadingState};
use crate::image::Color;

#[derive(Clone)]
pub struct ShadingCache {
    samples: [Option<Sample>; 256],
    depth: usize,
    pub hits: u64,
    pub misses: u64,
    pub sum_depth: u64,
    pub num_caches: u64,
    dir_tolerance: f32,
    normal_tolerance: f32,
}

#[derive(Clone)]
struct Sample {
    instance_ptr: *const crate::core::Instance,
    shader: Arc<dyn Shader>,
    nx: f32,
    ny: f32,
    nz: f32,
    dx: f32,
    dy: f32,
    dz: f32,
    color: Color,
}

impl ShadingCache {
    pub fn new(dir_tolerance: f32, normal_tolerance: f32) -> Self {
        Self {
            samples: std::array::from_fn(|_| None),
            depth: 0,
            hits: 0,
            misses: 0,
            sum_depth: 0,
            num_caches: 0,
            dir_tolerance,
            normal_tolerance,
        }
    }

    pub fn reset(&mut self) {
        self.sum_depth += self.depth as u64;
        if self.depth > 0 {
            self.num_caches += 1;
        }
        for slot in self.samples.iter_mut() {
            *slot = None;
        }
        self.depth = 0;
    }

    pub fn lookup(&mut self, state: &ShadingState, shader: &Arc<dyn Shader>) -> Option<Color> {
        let normal = state.normal()?;
        let ray = state.ray()?;
        let instance_ptr = state.instance_ptr();
        if instance_ptr.is_null() {
            return None;
        }
        // search further
        for idx in 0..self.depth {
            if let Some(sample) = &self.samples[idx] {
                if sample.instance_ptr != instance_ptr {
                    continue;
                }
                if !Arc::ptr_eq(&sample.shader, shader) {
                    continue;
                }
                if ray.dot_components(sample.dx, sample.dy, sample.dz) < 1.0 - self.dir_tolerance {
                    continue;
                }
                if normal.dot_components(sample.nx, sample.ny, sample.nz) < 1.0 - self.normal_tolerance {
                    continue;
                }
                self.hits += 1;
                return Some(sample.color);
            }
        }
        self.misses += 1;
        None
    }

    pub fn add(&mut self, state: &ShadingState, shader: &Arc<dyn Shader>, color: Color) {
        if state.normal().is_none() || self.depth >= self.samples.len() {
            return;
        }
        let normal = match state.normal() {
            Some(n) => *n,
            None => return,
        };
        let ray = match state.ray() {
            Some(r) => *r,
            None => return,
        };
        let instance_ptr = state.instance_ptr();
        if instance_ptr.is_null() {
            return;
        }
        let sample = Sample {
            instance_ptr,
            shader: shader.clone(),
            nx: normal.x,
            ny: normal.y,
            nz: normal.z,
            dx: ray.dx,
            dy: ray.dy,
            dz: ray.dz,
            color,
        };
        self.samples[self.depth] = Some(sample);
        self.depth += 1;
    }
}
