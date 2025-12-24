use std::sync::Arc;

use crate::core::parameter::light::LightParameter;
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{Instance, LightSample, LightSource, PrimitiveList, RenderObject, Shader, ShadingState};
use crate::core::primitive::TriangleMesh;
use crate::image::Color;
use crate::math::{BoundingBox, MathUtils, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::ITraceAPI;

/// Area light built from an explicit triangle mesh.
#[derive(Clone)]
pub struct TriangleMeshLight {
    mesh: TriangleMesh,
    radiance: Color,
    num_samples: i32,
    areas: Vec<f32>,
    total_area: f32,
    ngs: Vec<Vector3>,
}

impl Default for TriangleMeshLight {
    fn default() -> Self {
        Self {
            mesh: TriangleMesh::default(),
            radiance: Color::WHITE,
            num_samples: 4,
            areas: Vec::new(),
            total_area: 0.0,
            ngs: Vec::new(),
        }
    }
}

impl TriangleMeshLight {
    fn intersect_triangle_kensler(&self, tri3: usize, ray: &mut Ray) -> bool {
        let triangles = self.mesh.triangles();
        let points = self.mesh.points();
        let a = 3 * triangles[tri3] as usize;
        let b = 3 * triangles[tri3 + 1] as usize;
        let c = 3 * triangles[tri3 + 2] as usize;
        let edge0x = points[b] - points[a];
        let edge0y = points[b + 1] - points[a + 1];
        let edge0z = points[b + 2] - points[a + 2];
        let edge1x = points[a] - points[c];
        let edge1y = points[a + 1] - points[c + 1];
        let edge1z = points[a + 2] - points[c + 2];
        let nx = edge0y * edge1z - edge0z * edge1y;
        let ny = edge0z * edge1x - edge0x * edge1z;
        let nz = edge0x * edge1y - edge0y * edge1x;
        let v = ray.dot_components(nx, ny, nz);
        let iv = 1.0 / v;
        let edge2x = points[a] - ray.ox;
        let edge2y = points[a + 1] - ray.oy;
        let edge2z = points[a + 2] - ray.oz;
        let va = nx * edge2x + ny * edge2y + nz * edge2z;
        let t = iv * va;
        if t <= 0.0 {
            return false;
        }
        let ix = edge2y * ray.dz - edge2z * ray.dy;
        let iy = edge2z * ray.dx - edge2x * ray.dz;
        let iz = edge2x * ray.dy - edge2y * ray.dx;
        let v1 = ix * edge1x + iy * edge1y + iz * edge1z;
        let beta = iv * v1;
        if beta < 0.0 {
            return false;
        }
        let v2 = ix * edge0x + iy * edge0y + iz * edge0z;
        if (v1 + v2) * v > v * v {
            return false;
        }
        let gamma = iv * v2;
        if gamma < 0.0 {
            return false;
        }
        // Apply a small bias so the shadow ray stops just
        // short of the emitter surface (prevents self-occlusion).
        ray.set_max(t - 1e-3);
        true
    }
}

impl RenderObject for TriangleMeshLight {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        // Legacy meshlight syntax:
        //   emit <color>
        //   radiance <scalar>
        // and it computes radianceColor = emitColor * scalar.
        // Keeping this behavior is important because glass scenes rely on specular rays
        // hitting the emitter geometry.
        let emit = pl.get_color("emit", Color::WHITE);
        let scale = pl.get_float(LightParameter::PARAM_RADIANCE, 1.0);
        let mut rad = emit;
        rad.scale(scale);
        self.radiance = rad;

        self.num_samples = pl.get_int(LightParameter::PARAM_SAMPLES, self.num_samples);
        if self.mesh.update(pl, api) {
            let tri_count = (self.mesh.triangles().len() / 3) as usize;
            self.areas = vec![0.0; tri_count];
            self.ngs = vec![Vector3::default(); tri_count];
            self.total_area = 0.0;
            for (i, tri3) in (0..self.mesh.triangles().len()).step_by(3).enumerate() {
                let a = self.mesh.triangles()[tri3];
                let b = self.mesh.triangles()[tri3 + 1];
                let c = self.mesh.triangles()[tri3 + 2];
                let v0 = self.mesh.get_point(a);
                let v1 = self.mesh.get_point(b);
                let v2 = self.mesh.get_point(c);
                let mut n = Point3::normal(&v0, &v1, &v2);
                let area = 0.5 * n.length();
                if area > 0.0 {
                    n.normalize();
                }
                self.areas[i] = area;
                self.total_area += area;
                self.ngs[i] = n;
            }
            true
        } else {
            false
        }
    }
}

impl PrimitiveList for TriangleMeshLight {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        self.mesh.get_world_bounds(o2w)
    }

    fn get_num_primitives(&self) -> i32 {
        self.mesh.get_num_primitives()
    }

    fn get_primitive_bound(&self, prim_id: i32, bound_index: i32) -> f32 {
        self.mesh.get_primitive_bound(prim_id, bound_index)
    }

    fn intersect_primitive(&self, ray: &mut Ray, prim_id: i32, state: &mut crate::core::IntersectionState) {
        self.mesh.intersect_primitive(ray, prim_id, state)
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        self.mesh.prepare_shading_state(state)
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> {
        self.mesh.get_baking_primitives()
    }
}

impl LightSource for TriangleMeshLight {
    fn get_num_samples(&self) -> i32 { self.num_samples * self.mesh.get_num_primitives() }

    fn get_samples(&self, state: &mut ShadingState) {
        let (Some(p), Some(n), Some(ng)) = (state.point().cloned(), state.normal().cloned(), state.geo_normal().cloned()) else { return; };
        if self.num_samples == 0 {
            return;
        }
        let triangles = self.mesh.triangles();
        for (i, tri3) in (0..triangles.len()).step_by(3).enumerate() {
            let mut p0 = Vector3::default();
            Point3::sub(&self.mesh.get_point(triangles[tri3]), &p, &mut p0);
            if Vector3::dot(&p0, &self.ngs[i]) >= 0.0 {
                continue;
            }
            let mut p1 = Vector3::default();
            Point3::sub(&self.mesh.get_point(triangles[tri3 + 1]), &p, &mut p1);
            let mut p2 = Vector3::default();
            Point3::sub(&self.mesh.get_point(triangles[tri3 + 2]), &p, &mut p2);
            if Vector3::dot(&p0, &n) <= 0.0 && Vector3::dot(&p1, &n) <= 0.0 && Vector3::dot(&p2, &n) <= 0.0 {
                continue;
            }
            p0.normalize();
            p1.normalize();
            p2.normalize();
            let dot = Vector3::dot(&p2, &p0);
            let mut h = Vector3::new(p2.x - dot * p0.x, p2.y - dot * p0.y, p2.z - dot * p0.z);
            let hlen = h.length();
            if hlen <= 1e-6 {
                continue;
            }
            h.div(hlen);
            let mut tmp0 = Vector3::default();
            Vector3::cross(&p0, &p1, &mut tmp0);
            let mut n0 = tmp0;
            let len0 = n0.length();
            if len0 <= 1e-6 {
                continue;
            }
            n0.div(len0);
            let mut tmp1 = Vector3::default();
            Vector3::cross(&p1, &p2, &mut tmp1);
            let mut n1 = tmp1;
            let len1 = n1.length();
            if len1 <= 1e-6 {
                continue;
            }
            n1.div(len1);
            let mut tmp2 = Vector3::default();
            Vector3::cross(&p2, &p0, &mut tmp2);
            let mut n2 = tmp2;
            let len2 = n2.length();
            if len2 <= 1e-6 {
                continue;
            }
            n2.div(len2);

            let cos_alpha = MathUtils::clamp_f(-Vector3::dot(&n2, &n0), -1.0, 1.0);
            let cos_beta = MathUtils::clamp_f(-Vector3::dot(&n0, &n1), -1.0, 1.0);
            let cos_gamma = MathUtils::clamp_f(-Vector3::dot(&n1, &n2), -1.0, 1.0);
            let alpha = cos_alpha.acos();
            let beta = cos_beta.acos();
            let gamma = cos_gamma.acos();
            let area = alpha + beta + gamma - std::f32::consts::PI;

            let cos_c = MathUtils::clamp_f(Vector3::dot(&p0, &p1), -1.0, 1.0);
            let salpha = alpha.sin();
            let product = salpha * cos_c;

            let samples = if state.diffuse_depth() > 0 { 1 } else { self.num_samples };
            let mut c = self.radiance;
            c.scale(area / samples as f32);
            for j in 0..samples {
                let rand_x = state.get_random(j, 0, samples);
                let rand_y = state.get_random(j, 1, samples);
                let phi = rand_x as f32 * area - alpha + std::f32::consts::PI;
                let sin_phi = phi.sin();
                let cos_phi = phi.cos();
                let u = cos_phi + cos_alpha;
                let v = sin_phi - product;
                let denom = salpha * (sin_phi * -v - cos_phi * u);
                if denom.abs() < 1e-6 {
                    continue;
                }
                let q = (-v + cos_alpha * (cos_phi * -v + sin_phi * u)) / denom;
                let mut q1 = 1.0 - q * q;
                if q1 < 0.0 {
                    q1 = 0.0;
                }
                let sqrt_q1 = q1.sqrt();
                let ncx = q * p0.x + sqrt_q1 * h.x;
                let ncy = q * p0.y + sqrt_q1 * h.y;
                let ncz = q * p0.z + sqrt_q1 * h.z;
                let dot_p1 = p1.dot_components(ncx, ncy, ncz);
                let z = 1.0 - rand_y as f32 * (1.0 - dot_p1);
                let mut z1 = 1.0 - z * z;
                if z1 < 0.0 {
                    z1 = 0.0;
                }
                let mut nd = Vector3::new(ncx - dot_p1 * p1.x, ncy - dot_p1 * p1.y, ncz - dot_p1 * p1.z);
                nd.normalize();
                let sqrt_z1 = z1.sqrt();
                let result = Vector3::new(z * p1.x + sqrt_z1 * nd.x, z * p1.y + sqrt_z1 * nd.y, z * p1.z + sqrt_z1 * nd.z);
                if Vector3::dot(&result, &n) > 0.0 && Vector3::dot(&result, &ng) > 0.0 && Vector3::dot(&result, &self.ngs[i]) < 0.0 {
                    let mut shadow_ray = Ray::from_point_dir(&p, &result);
                    if !self.intersect_triangle_kensler(tri3, &mut shadow_ray) {
                        continue;
                    }
                    let mut sample = LightSample::new();
                    sample.set_shadow_ray(shadow_ray);
                    sample.set_radiance(c, c);
                    sample.trace_shadow(state);
                    state.add_sample(sample);
                }
            }
        }
    }

    fn get_photon(&self, rand_x1: f64, rand_y1: f64, rand_x2: f64, rand_y2: f64, p: &mut Point3, dir: &mut Vector3, power: &mut Color) {
        if self.areas.is_empty() || self.total_area == 0.0 {
            return;
        }
        let mut rnd = rand_x1 * self.total_area as f64;
        let mut tri_index = self.areas.len() - 1;
        for (i, area) in self.areas.iter().enumerate() {
            if rnd < *area as f64 {
                tri_index = i;
                break;
            }
            rnd -= *area as f64;
        }
        rnd /= self.areas[tri_index] as f64;
        let s = (1.0 - rand_x2).sqrt();
        let u = (rand_y2 * s) as f32;
        let v = (1.0 - s) as f32;
        let w = 1.0 - u - v;
        let tri3 = tri_index * 3;
        let triangles = self.mesh.triangles();
        let index0 = triangles[tri3];
        let index1 = triangles[tri3 + 1];
        let index2 = triangles[tri3 + 2];
        let v0 = self.mesh.get_point(index0);
        let v1 = self.mesh.get_point(index1);
        let v2 = self.mesh.get_point(index2);
        p.x = w * v0.x + u * v1.x + v * v2.x;
        p.y = w * v0.y + u * v1.y + v * v2.y;
        p.z = w * v0.z + u * v1.z + v * v2.z;
        p.x += 0.001 * self.ngs[tri_index].x;
        p.y += 0.001 * self.ngs[tri_index].y;
        p.z += 0.001 * self.ngs[tri_index].z;
        let onb = OrthoNormalBasis::make_from_w(&self.ngs[tri_index]);
        let phi = (2.0 * std::f64::consts::PI * rnd) as f32;
        let s_dir = rand_y1.sqrt() as f32;
        let z_dir = (1.0 - rand_y1) as f32;
        let local = Vector3::new(phi.cos() * s_dir, phi.sin() * s_dir, z_dir.sqrt());
        *dir = onb.transform(&local);
        *power = self.radiance;
        power.scale(self.areas[tri_index] * std::f32::consts::PI);
    }

    fn get_power(&self) -> f32 {
        self.radiance.copy().scale(self.total_area * std::f32::consts::PI).luminance()
    }

    fn create_instance(&self) -> Option<crate::core::Instance> {
        // Mirror Java: create a temporary instance that uses this light as both
        // primitive and shader so specular rays can see the emitter.
        let light_arc = Arc::new(self.clone());
        let primitives: Arc<dyn PrimitiveList> = light_arc.clone();
        let shader: Arc<dyn Shader> = light_arc.clone();
        let inst_arc = Instance::create_temporary(primitives, Matrix4::IDENTITY, shader)?;
        match Arc::try_unwrap(inst_arc) {
            Ok(inst) => Some(inst),
            Err(shared) => Some((*shared).clone()),
        }
    }
}

impl Shader for TriangleMeshLight {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if !state.include_lights() {
            return Color::BLACK;
        }
        state.faceforward();
        if state.is_behind() {
            Color::BLACK
        } else {
            self.radiance
        }
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {
        // mesh lights do not scatter photons
    }
}
