use std::sync::Arc;

use crate::core::{InterpolationType, IntersectionState, PrimitiveList, RenderObject, ShadingState, Shader};
use crate::core::ray::Ray;
use crate::image::Color;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Vector3};
use crate::system::{Module, UI};
use crate::ITraceAPI;

/// Hair strand primitive list with per-vertex widths, mirroring Java's Hair implementation.
#[derive(Clone)]
pub struct Hair {
    num_segments: i32,
    points: Vec<f32>,
    widths: HairWidth,
}

#[derive(Clone)]
struct HairWidth {
    interp: InterpolationType,
    data: Vec<f32>,
}

impl Default for Hair {
    fn default() -> Self {
        Self {
            num_segments: 1,
            points: Vec::new(),
            widths: HairWidth { interp: InterpolationType::NONE, data: vec![1.0] },
        }
    }
}

impl HairWidth {
    fn sample(&self, idx: usize) -> f32 {
        match self.interp {
            InterpolationType::NONE => self.data.get(0).copied().unwrap_or(1.0),
            InterpolationType::VERTEX => self.data.get(idx).copied().unwrap_or_else(|| {
                UI::print_warning(Module::HAIR, format!("Missing width sample at index {}", idx));
                0.0
            }),
            _ => 0.0,
        }
    }
}

impl Hair {
    fn num_hairs(&self) -> usize {
        if self.num_segments <= 0 {
            return 0;
        }
        let per_hair = (self.num_segments + 1) as usize;
        self.points.len() / (3 * per_hair)
    }

    fn tangent(&self, line: i32, v0: usize, v: f32) -> Vector3 {
        let seg_len = 3;
        let v1 = v0 + seg_len;
        let mut curr = Vector3::new(
            self.points[v1] - self.points[v0],
            self.points[v1 + 1] - self.points[v0 + 1],
            self.points[v1 + 2] - self.points[v0 + 2],
        );
        curr.normalize();
        if line == 0 || line == self.num_segments - 1 {
            return curr;
        }
        if v <= 0.5 {
            let v_prev = v0 - seg_len;
            let mut prev = Vector3::new(
                self.points[v0] - self.points[v_prev],
                self.points[v0 + 1] - self.points[v_prev + 1],
                self.points[v0 + 2] - self.points[v_prev + 2],
            );
            prev.normalize();
            let t = v + 0.5;
            let s = 1.0 - t;
            Vector3::new(prev.x * s + curr.x * t, prev.y * s + curr.y * t, prev.z * s + curr.z * t)
        } else {
            let v_next = v1 + seg_len;
            let mut next = Vector3::new(
                self.points[v_next] - self.points[v1],
                self.points[v_next + 1] - self.points[v1 + 1],
                self.points[v_next + 2] - self.points[v1 + 2],
            );
            next.normalize();
            let t = 1.5 - v;
            let s = 1.0 - t;
            Vector3::new(next.x * s + curr.x * t, next.y * s + curr.y * t, next.z * s + curr.z * t)
        }
    }

    fn width_for(&self, idx: usize) -> f32 {
        self.widths.sample(idx)
    }
}

impl PrimitiveList for Hair {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        if self.points.is_empty() {
            return None;
        }
        let mut b = BoundingBox::new_empty();
        for (i, chunk) in self.points.chunks_exact(3).enumerate() {
            let w = 0.5 * self.width_for(i);
            b.include_components(chunk[0] - w, chunk[1] - w, chunk[2] - w);
            b.include_components(chunk[0] + w, chunk[1] + w, chunk[2] + w);
        }
        Some(match o2w {
            Some(m) => m.transform_bbox(&b),
            None => b,
        })
    }

    fn get_num_primitives(&self) -> i32 {
        let hairs = self.num_hairs();
        (self.num_segments as usize * hairs) as i32
    }

    fn get_primitive_bound(&self, prim_id: i32, bound_index: i32) -> f32 {
        let hair = prim_id / self.num_segments;
        let line = prim_id % self.num_segments;
        let per_hair = (self.num_segments + 1) as usize;
        let v_root = (hair as usize) * 3 * per_hair;
        let v0 = v_root + (line as usize) * 3;
        let v1 = v0 + 3;
        let axis = (bound_index >> 1) as usize;
        let half0 = 0.5 * self.width_for((hair as usize) * per_hair + line as usize);
        let half1 = 0.5 * self.width_for((hair as usize) * per_hair + line as usize + 1);
        let min0 = self.points[v0 + axis] - half0;
        let min1 = self.points[v1 + axis] - half1;
        if bound_index & 1 == 0 {
            min0.min(min1)
        } else {
            let max0 = self.points[v0 + axis] + half0;
            let max1 = self.points[v1 + axis] + half1;
            max0.max(max1)
        }
    }

    fn intersect_primitive(&self, ray: &mut Ray, prim_id: i32, state: &mut IntersectionState) {
        let hair = prim_id / self.num_segments;
        let line = prim_id % self.num_segments;
        let per_hair = (self.num_segments + 1) as usize;
        let v_root = (hair as usize) * 3 * per_hair;
        let v0 = v_root + (line as usize) * 3;
        let v1 = v0 + 3;

        let vx = self.points[v1] - self.points[v0];
        let vy = self.points[v1 + 1] - self.points[v0 + 1];
        let vz = self.points[v1 + 2] - self.points[v0 + 2];

        let ux = ray.dy * vz - ray.dz * vy;
        let uy = ray.dz * vx - ray.dx * vz;
        let uz = ray.dx * vy - ray.dy * vx;
        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;
        let det = nx * ray.dx + ny * ray.dy + nz * ray.dz;
        if det.abs() < 1e-8 {
            return;
        }
        let t = (nx * (self.points[v0] - ray.ox) + ny * (self.points[v0 + 1] - ray.oy) + nz * (self.points[v0 + 2] - ray.oz)) / det;
        if !ray.is_inside(t) {
            return;
        }

        let px = ray.ox + t * ray.dx;
        let py = ray.oy + t * ray.dy;
        let pz = ray.oz + t * ray.dz;
        let qx = px - self.points[v0];
        let qy = py - self.points[v0 + 1];
        let qz = pz - self.points[v0 + 2];
        let denom = vx * vx + vy * vy + vz * vz;
        if denom == 0.0 {
            return;
        }
        let q = (vx * qx + vy * qy + vz * qz) / denom;

        let vn = (hair as usize) * per_hair + line as usize;
        let width0 = self.width_for(vn);
        let width1 = self.width_for(vn + 1);

        let hit = if q <= 0.0 {
            if line == 0 {
                false
            } else {
                let dx = self.points[v0] - px;
                let dy = self.points[v0 + 1] - py;
                let dz = self.points[v0 + 2] - pz;
                let d2 = dx * dx + dy * dy + dz * dz;
                d2 < (width0 * width0 * 0.25)
            }
        } else if q >= 1.0 {
            let dx = self.points[v1] - px;
            let dy = self.points[v1 + 1] - py;
            let dz = self.points[v1 + 2] - pz;
            let d2 = dx * dx + dy * dy + dz * dz;
            d2 < (width1 * width1 * 0.25)
        } else {
            let dx = self.points[v0] + q * vx - px;
            let dy = self.points[v0 + 1] + q * vy - py;
            let dz = self.points[v0 + 2] + q * vz - pz;
            let d2 = dx * dx + dy * dy + dz * dz;
            let width = (1.0 - q) * width0 + q * width1;
            d2 < (width * width * 0.25)
        };

        if hit {
            ray.set_max(t);
            state.set_intersection_uvw(prim_id, 0.0, q, 0.0);
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        let Some(ray) = state.ray().cloned() else { return; };
            let inst_ptr = state.instance_ptr();
            if inst_ptr.is_null() {
                return;
            }
            // Safety: pointer originates from the scene's owned instance list.
            let inst = unsafe { &*inst_ptr };
        let mut hit_point = crate::math::Point3::default();
        ray.point_into(&mut hit_point);
        state.set_point(hit_point);
        let prim_id = state.primitive_id();
        let hair = prim_id / self.num_segments;
        let line = prim_id % self.num_segments;
        let v_root = (hair as usize) * 3 * (self.num_segments as usize + 1);
        let v0 = v_root + (line as usize) * 3;
        let t_vec = self.tangent(line, v0, state.v());
        let mut world_tangent = inst.object_to_world(state.time()).transform_v(&t_vec);
        world_tangent.normalize();
        let basis = OrthoNormalBasis::make_from_wv(&world_tangent, &Vector3::new(-ray.dx, -ray.dy, -ray.dz));
        state.set_basis(basis);
        state.set_normal(world_tangent);
        state.set_geo_normal(world_tangent);
        if let Some(shader) = inst.get_shader(0) {
            state.set_shader(Some(shader));
        } else {
            state.set_shader(Some(Arc::new(self.clone())));
        }
        state.faceforward();
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> {
        None
    }
}

impl RenderObject for Hair {
    fn update(&mut self, pl: &mut crate::core::ParameterList, _api: &mut ITraceAPI) -> bool {
        self.num_segments = pl.get_int("segments", self.num_segments);
        if self.num_segments < 1 {
            UI::print_error(Module::HAIR, format!("Invalid number of segments: {}", self.num_segments));
            return false;
        }

        if let Some(points) = pl.get_point_array("points") {
            if points.interp != InterpolationType::VERTEX {
                UI::print_error(Module::HAIR, format!("Point interpolation type must be 'vertex' - was {:?}", points.interp));
                return false;
            }
            if let Some(data) = points.data {
                self.points = data;
            }
        }
        if self.points.is_empty() {
            UI::print_error(Module::HAIR, "Unable to update hair - vertices are missing".to_string());
            return false;
        }

        pl.set_vertex_count((self.points.len() / 3) as i32);

        if let Some(widths) = pl.get_float_array("widths") {
            if matches!(widths.interp, InterpolationType::NONE | InterpolationType::VERTEX) {
                if let Some(data) = widths.data {
                    self.widths = HairWidth { interp: widths.interp, data };
                }
            } else {
                UI::print_warning(Module::HAIR, format!("Width interpolation {:?} not supported -- ignoring", widths.interp));
            }
        }

        true
    }
}

impl Shader for Hair {
    fn get_radiance(&self, _state: &mut ShadingState) -> Color { Color::WHITE }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
