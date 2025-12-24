use crate::core::{FloatParameter, InterpolationType, IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::math::{BoundingBox, MathUtils, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::system::{Module, UI};
use crate::ITraceAPI;

/// Quad mesh primitive with per-vertex or face-varying attributes.
pub struct QuadMesh {
    points: Vec<f32>,
    quads: Vec<i32>,
    normals: FloatParameter,
    uvs: FloatParameter,
    face_shaders: Vec<u8>,
}

impl Default for QuadMesh {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            quads: Vec::new(),
            normals: FloatParameter::new(InterpolationType::NONE, None),
            uvs: FloatParameter::new(InterpolationType::NONE, None),
            face_shaders: Vec::new(),
        }
    }
}

impl QuadMesh {
    fn quad_indices(&self, prim_id: i32) -> (usize, usize, usize, usize) {
        let base = prim_id as usize * 4;
        (
            self.quads[base] as usize,
            self.quads[base + 1] as usize,
            self.quads[base + 2] as usize,
            self.quads[base + 3] as usize,
        )
    }

    fn point(&self, idx: usize) -> Point3 {
        let i = idx * 3;
        Point3::new(self.points[i], self.points[i + 1], self.points[i + 2])
    }
}

impl RenderObject for QuadMesh {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        if let Some(quads) = pl.get_int_array("quads") {
            self.quads = quads;
        }
        if self.quads.is_empty() {
            UI::print_error(Module::GEOM, "Unable to update mesh - quad indices are missing".to_string());
            return false;
        }
        if self.quads.len() % 4 != 0 {
            UI::print_warning(Module::GEOM, "Quad index data is not a multiple of 4 - some quads may be missing".to_string());
        }
        pl.set_face_count((self.quads.len() / 4) as i32);

        if let Some(points) = pl.get_point_array("points") {
            if points.interp != InterpolationType::VERTEX {
                UI::print_error(Module::GEOM, format!("Point interpolation type must be 'vertex' - was {:?}", points.interp));
                return false;
            }
            if let Some(data) = points.data {
                self.points = data;
            }
        }
        if self.points.is_empty() {
            UI::print_error(Module::GEOM, "Unable to update mesh - vertices are missing".to_string());
            return false;
        }
        pl.set_vertex_count((self.points.len() / 3) as i32);
        pl.set_face_vertex_count((self.quads.len()) as i32);

        if let Some(normals) = pl.get_vector_array("normals") {
            self.normals = normals;
        }
        if let Some(uvs) = pl.get_texcoord_array("uvs") {
            self.uvs = uvs;
        }
        if let Some(face_shaders) = pl.get_int_array("faceshaders") {
            if face_shaders.len() == self.quads.len() / 4 {
                self.face_shaders = face_shaders.iter().map(|v| (*v as i32 & 0xFF) as u8).collect();
            }
        }
        true
    }
}

impl PrimitiveList for QuadMesh {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        if self.points.is_empty() { return None; }
        let mut bounds = BoundingBox::new_empty();
        for chunk in self.points.chunks_exact(3) {
            bounds.include_components(chunk[0], chunk[1], chunk[2]);
        }
        Some(match o2w { Some(m) => m.transform_bbox(&bounds), None => bounds })
    }

    fn get_num_primitives(&self) -> i32 { (self.quads.len() / 4) as i32 }

    fn get_primitive_bound(&self, prim_id: i32, i: i32) -> f32 {
        let (a, b, c, d) = self.quad_indices(prim_id);
        let axis = (i >> 1) as usize;
        let (pa, pb, pc, pd) = (
            self.points[a * 3 + axis],
            self.points[b * 3 + axis],
            self.points[c * 3 + axis],
            self.points[d * 3 + axis],
        );
        if (i & 1) == 0 { MathUtils::min_f4(pa, pb, pc, pd) } else { MathUtils::max_f4(pa, pb, pc, pd) }
    }

    fn intersect_primitive(&self, ray: &mut Ray, prim_id: i32, state: &mut IntersectionState) {
        let (p0i, p1i, p2i, p3i) = self.quad_indices(prim_id);
        let p0 = self.point(p0i);
        let p1 = self.point(p1i);
        let p2 = self.point(p2i);
        let p3 = self.point(p3i);

        let a = [p2.x - p3.x - p1.x + p0.x, p2.y - p3.y - p1.y + p0.y, p2.z - p3.z - p1.z + p0.z];
        let b = [p1.x - p0.x, p1.y - p0.y, p1.z - p0.z];
        let c = [p3.x - p0.x, p3.y - p0.y, p3.z - p0.z];
        let r = [ray.ox - p0.x, ray.oy - p0.y, ray.oz - p0.z];
        let q = [ray.dx, ray.dy, ray.dz];

        let mut x = 0;
        let mut y = 1;
        let mut z = 2;
        let absqx = ray.dx.abs();
        let absqy = ray.dy.abs();
        let absqz = ray.dz.abs();
        if absqy > absqz && absqy > absqx {
            x = 1;
            y = 0;
        } else if absqz > absqx {
            x = 2;
            z = 0;
        }

        let cxz = c[x] * q[z] - c[z] * q[x];
        let cyx = c[y] * q[x] - c[x] * q[y];
        let czy = c[z] * q[y] - c[y] * q[z];
        let rxz = r[x] * q[z] - r[z] * q[x];
        let ryx = r[y] * q[x] - r[x] * q[y];
        let rzy = r[z] * q[y] - r[y] * q[z];
        let bxy = b[x] * q[y] - b[y] * q[x];
        let byz = b[y] * q[z] - b[z] * q[y];
        let bzx = b[z] * q[x] - b[x] * q[z];
        let a_coeff = a[x] * byz + a[y] * bzx + a[z] * bxy;
        if a_coeff == 0.0 {
            let b_coeff = b[x] * czy + b[y] * cxz + b[z] * cyx;
            let c_coeff = c[x] * rzy + c[y] * rxz + c[z] * ryx;
            let u = -c_coeff / b_coeff;
            if u >= 0.0 && u <= 1.0 {
                let v = (u * bxy + ryx) / cyx;
                if v >= 0.0 && v <= 1.0 {
                    let t = (b[x] * u + c[x] * v - r[x]) / q[x];
                    if ray.is_inside(t) {
                        ray.set_max(t);
                        state.set_intersection_uvw(prim_id, u, v, 0.0);
                    }
                }
            }
        } else {
            let b_coeff = a[x] * rzy + a[y] * rxz + a[z] * ryx + b[x] * czy + b[y] * cxz + b[z] * cyx;
            let c_coeff = c[x] * rzy + c[y] * rxz + c[z] * ryx;
            let discrim = b_coeff * b_coeff - 4.0 * a_coeff * c_coeff;
            if !(c_coeff * (a_coeff + b_coeff + c_coeff) > 0.0 && (discrim < 0.0 || a_coeff * c_coeff < 0.0 || b_coeff / a_coeff > 0.0 || b_coeff / a_coeff < -2.0)) {
                let qv = if b_coeff > 0.0 {
                    -0.5 * (b_coeff + discrim.sqrt())
                } else {
                    -0.5 * (b_coeff - discrim.sqrt())
                };
                let axy = a[x] * q[y] - a[y] * q[x];
                let mut u = qv / a_coeff;
                if u >= 0.0 && u <= 1.0 {
                    let d = u * axy - cyx;
                    let v = -(u * bxy + ryx) / d;
                    if v >= 0.0 && v <= 1.0 {
                        let t = (a[x] * u * v + b[x] * u + c[x] * v - r[x]) / q[x];
                        if ray.is_inside(t) {
                            ray.set_max(t);
                            state.set_intersection_uvw(prim_id, u, v, 0.0);
                        }
                    }
                }
                u = c_coeff / qv;
                if u >= 0.0 && u <= 1.0 {
                    let d = u * axy - cyx;
                    let v = -(u * bxy + ryx) / d;
                    if v >= 0.0 && v <= 1.0 {
                        let t = (a[x] * u * v + b[x] * u + c[x] * v - r[x]) / q[x];
                        if ray.is_inside(t) {
                            ray.set_max(t);
                            state.set_intersection_uvw(prim_id, u, v, 0.0);
                        }
                    }
                }
            }
        }
    }

    fn prepare_shading_state(&self, state: &mut ShadingState) {
        let inst_ptr = state.instance_ptr();
        if inst_ptr.is_null() {
            return;
        }
        // Safety: pointer originates from the scene's owned instance list.
        let inst = unsafe { &*inst_ptr };
        let prim_id = state.primitive_id();
        let u = state.u();
        let v = state.v();
        if let Some(ray) = state.ray().cloned() {
            let mut p = Point3::default();
            ray.point_into(&mut p);
            state.set_point(p);
        }
        let (i0, i1, i2, i3) = self.quad_indices(prim_id);
        let v0 = self.point(i0);
        let v1 = self.point(i1);
        let v2 = self.point(i2);
        let v3 = self.point(i3);

        let tan_u = Vector3::new(
            (1.0 - v) * (v1.x - v0.x) + v * (v2.x - v3.x),
            (1.0 - v) * (v1.y - v0.y) + v * (v2.y - v3.y),
            (1.0 - v) * (v1.z - v0.z) + v * (v2.z - v3.z),
        );
        let tan_v = Vector3::new(
            (1.0 - u) * (v3.x - v0.x) + u * (v2.x - v1.x),
            (1.0 - u) * (v3.y - v0.y) + u * (v2.y - v1.y),
            (1.0 - u) * (v3.z - v0.z) + u * (v2.z - v1.z),
        );

        let mut ng = Vector3::default();
        Vector3::cross(&tan_u, &tan_v, &mut ng);
        ng = state.transform_normal_object_to_world(&ng);
        ng.normalize();
        state.set_geo_normal(ng);

        let mut shade_n = ng;
        match self.normals.interp {
            InterpolationType::VERTEX => {
                if let Some(data) = self.normals.data.as_ref() {
                    let i0 = i0 * 3;
                    let i1 = i1 * 3;
                    let i2 = i2 * 3;
                    let i3 = i3 * 3;
                    shade_n.x = (1.0 - u) * (1.0 - v) * data[i0] + u * (1.0 - v) * data[i1] + u * v * data[i2] + (1.0 - u) * v * data[i3];
                    shade_n.y = (1.0 - u) * (1.0 - v) * data[i0 + 1] + u * (1.0 - v) * data[i1 + 1] + u * v * data[i2 + 1] + (1.0 - u) * v * data[i3 + 1];
                    shade_n.z = (1.0 - u) * (1.0 - v) * data[i0 + 2] + u * (1.0 - v) * data[i1 + 2] + u * v * data[i2 + 2] + (1.0 - u) * v * data[i3 + 2];
                    shade_n = state.transform_normal_object_to_world(&shade_n);
                    shade_n.normalize();
                }
            }
            InterpolationType::FACEVARYING => {
                if let Some(data) = self.normals.data.as_ref() {
                    let idx = prim_id as usize * 12;
                    shade_n.x = (1.0 - u) * (1.0 - v) * data[idx] + u * (1.0 - v) * data[idx + 3] + u * v * data[idx + 6] + (1.0 - u) * v * data[idx + 9];
                    shade_n.y = (1.0 - u) * (1.0 - v) * data[idx + 1] + u * (1.0 - v) * data[idx + 4] + u * v * data[idx + 7] + (1.0 - u) * v * data[idx + 10];
                    shade_n.z = (1.0 - u) * (1.0 - v) * data[idx + 2] + u * (1.0 - v) * data[idx + 5] + u * v * data[idx + 8] + (1.0 - u) * v * data[idx + 11];
                    shade_n = state.transform_normal_object_to_world(&shade_n);
                    shade_n.normalize();
                }
            }
            _ => {}
        }
        state.set_normal(shade_n);

        match self.uvs.interp {
            InterpolationType::VERTEX => {
                if let Some(data) = self.uvs.data.as_ref() {
                    let idx0 = i0 * 2;
                    let idx1 = i1 * 2;
                    let idx2 = i2 * 2;
                    let idx3 = i3 * 2;
                    let uv0 = (data[idx0], data[idx0 + 1]);
                    let uv1 = (data[idx1], data[idx1 + 1]);
                    let uv2 = (data[idx2], data[idx2 + 1]);
                    let uv3 = (data[idx3], data[idx3 + 1]);
                    let uv = (
                        (1.0 - u) * (1.0 - v) * uv0.0 + u * (1.0 - v) * uv1.0 + u * v * uv2.0 + (1.0 - u) * v * uv3.0,
                        (1.0 - u) * (1.0 - v) * uv0.1 + u * (1.0 - v) * uv1.1 + u * v * uv2.1 + (1.0 - u) * v * uv3.1,
                    );
                    state.set_texcoord(uv.0, uv.1);
                }
            }
            InterpolationType::FACEVARYING => {
                if let Some(data) = self.uvs.data.as_ref() {
                    let idx = prim_id as usize * 8;
                    let uv0 = (data[idx], data[idx + 1]);
                    let uv1 = (data[idx + 2], data[idx + 3]);
                    let uv2 = (data[idx + 4], data[idx + 5]);
                    let uv3 = (data[idx + 6], data[idx + 7]);
                    let uv = (
                        (1.0 - u) * (1.0 - v) * uv0.0 + u * (1.0 - v) * uv1.0 + u * v * uv2.0 + (1.0 - u) * v * uv3.0,
                        (1.0 - u) * (1.0 - v) * uv0.1 + u * (1.0 - v) * uv1.1 + u * v * uv2.1 + (1.0 - u) * v * uv3.1,
                    );
                    state.set_texcoord(uv.0, uv.1);
                }
            }
            _ => {}
        }

        state.set_basis(OrthoNormalBasis::make_from_w(state.normal().unwrap()));
        let shader_index = self.face_shaders.get(prim_id as usize).copied().unwrap_or(0) as usize;
        state.set_shader(inst.get_shader(shader_index));
        state.set_modifier(inst.get_modifier(shader_index));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}
