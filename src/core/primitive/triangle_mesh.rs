use crate::core::{FloatParameter, InterpolationType, IntersectionState, PrimitiveList, RenderObject, ShadingState};
use crate::core::ray::Ray;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::system::{Module, UI};
use crate::ITraceAPI;

/// Triangle mesh primitive list using simple per-triangle intersection.
#[derive(Clone)]
pub struct TriangleMesh {
    points: Vec<f32>,   // xyz triplets
    triangles: Vec<i32>,
    normals: FloatParameter,
    uvs: FloatParameter,
    face_shaders: Vec<u8>,
    backface_cull: bool,
}

impl Default for TriangleMesh {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            triangles: Vec::new(),
            normals: FloatParameter::new(InterpolationType::NONE, None),
            uvs: FloatParameter::new(InterpolationType::NONE, None),
            face_shaders: Vec::new(),
            backface_cull: false,
        }
    }
}

impl TriangleMesh {
    #[inline]
    fn v(&self, idx: i32) -> (f32, f32, f32) {
        let i = (idx as usize) * 3;
        (self.points[i], self.points[i + 1], self.points[i + 2])
    }

    #[inline]
    fn tri_indices(&self, prim_id: i32) -> (i32, i32, i32) {
        let i = (prim_id as usize) * 3;
        (self.triangles[i], self.triangles[i + 1], self.triangles[i + 2])
    }

    /// Triangle index array (read-only).
    pub fn triangles(&self) -> &[i32] {
        &self.triangles
    }

    /// Fetch a point by vertex index as a Point3.
    pub fn get_point(&self, idx: i32) -> Point3 {
        let (x, y, z) = self.v(idx);
        Point3::new(x, y, z)
    }

    /// Raw point buffer (xyz triplets).
    pub fn points(&self) -> &[f32] {
        &self.points
    }
}

impl PrimitiveList for TriangleMesh {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        if self.points.is_empty() {
            return None;
        }
        let mut b = BoundingBox::from_point(&Point3::new(self.points[0], self.points[1], self.points[2]));
        for chunk in self.points.chunks_exact(3) {
            b.include_components(chunk[0], chunk[1], chunk[2]);
        }
        Some(match o2w {
            Some(m) => m.transform_bbox(&b),
            None => b,
        })
    }

    fn get_num_primitives(&self) -> i32 {
        (self.triangles.len() / 3) as i32
    }

    fn get_primitive_bound(&self, prim_id: i32, bound_index: i32) -> f32 {
        let (i0, i1, i2) = self.tri_indices(prim_id);
        let (x0, y0, z0) = self.v(i0);
        let (x1, y1, z1) = self.v(i1);
        let (x2, y2, z2) = self.v(i2);
        match bound_index {
            0 => x0.min(x1.min(x2)),
            1 => x0.max(x1.max(x2)),
            2 => y0.min(y1.min(y2)),
            3 => y0.max(y1.max(y2)),
            4 => z0.min(z1.min(z2)),
            5 => z0.max(z1.max(z2)),
            _ => 0.0,
        }
    }

    fn intersect_primitive(&self, ray: &mut Ray, prim_id: i32, state: &mut IntersectionState) {
        // Match Java's TriangleMesh.intersectTriangleKensler().
        let (i0, i1, i2) = self.tri_indices(prim_id);
        let (p0x, p0y, p0z) = self.v(i0);
        let (p1x, p1y, p1z) = self.v(i1);
        let (p2x, p2y, p2z) = self.v(i2);

        // edge0 = b - a
        let edge0x = p1x - p0x;
        let edge0y = p1y - p0y;
        let edge0z = p1z - p0z;
        // edge1 = a - c
        let edge1x = p0x - p2x;
        let edge1y = p0y - p2y;
        let edge1z = p0z - p2z;

        // n = edge0 x edge1
        let nx = edge0y * edge1z - edge0z * edge1y;
        let ny = edge0z * edge1x - edge0x * edge1z;
        let nz = edge0x * edge1y - edge0y * edge1x;

        // v = ray.dot(n)
        let v = ray.dot_components(nx, ny, nz);
        let iv = 1.0 / v;

        // edge2 = a - ray.origin
        let edge2x = p0x - ray.ox;
        let edge2y = p0y - ray.oy;
        let edge2z = p0z - ray.oz;
        let va = nx * edge2x + ny * edge2y + nz * edge2z;
        let t = iv * va;
        if !ray.is_inside(t) {
            return;
        }

        // i = edge2 x ray.dir
        let ix = edge2y * ray.dz - edge2z * ray.dy;
        let iy = edge2z * ray.dx - edge2x * ray.dz;
        let iz = edge2x * ray.dy - edge2y * ray.dx;
        let v1 = ix * edge1x + iy * edge1y + iz * edge1z;
        let beta = iv * v1;
        if beta < 0.0 {
            return;
        }
        let v2 = ix * edge0x + iy * edge0y + iz * edge0z;
        if (v1 + v2) * v > v * v {
            return;
        }
        let gamma = iv * v2;
        if gamma < 0.0 {
            return;
        }

        ray.set_max(t);
        state.set_intersection_uvw(prim_id, beta, gamma, 1.0 - beta - gamma);
    }

    fn prepare_shading_state(&self, _state: &mut ShadingState) {
        // Shading state population (point, normals, shader) when hit data is available.
        let Some(state_ray) = _state.ray().cloned() else { return; };
        let inst_ptr = _state.instance_ptr();
        if inst_ptr.is_null() {
            return;
        }
        // Safety: pointer originates from the scene's owned instance list.
        let inst = unsafe { &*inst_ptr };
        let prim_id = _state.primitive_id();

        let u = _state.u();
        let v = _state.v();
        let w = _state.w();

        // Compute hit point in world space using current ray t_max.
        let mut hit_point = Point3::default();
        state_ray.point_into(&mut hit_point);
        _state.set_point(hit_point);

        // Fetch triangle vertices
        let (i0, i1, i2) = self.tri_indices(prim_id);
        let (p0x, p0y, p0z) = self.v(i0);
        let (p1x, p1y, p1z) = self.v(i1);
        let (p2x, p2y, p2z) = self.v(i2);

        // Geometric normal (match Java): compute in object space then transform with normal matrix.
        let v0p = Point3::new(p0x, p0y, p0z);
        let v1p = Point3::new(p1x, p1y, p1z);
        let v2p = Point3::new(p2x, p2y, p2z);
        let e1 = Vector3::new(v1p.x - v0p.x, v1p.y - v0p.y, v1p.z - v0p.z);
        let e2 = Vector3::new(v2p.x - v0p.x, v2p.y - v0p.y, v2p.z - v0p.z);
        let mut geo_n_obj = Vector3::default();
        Vector3::cross(&e1, &e2, &mut geo_n_obj);
        let mut geo_n = _state.transform_normal_object_to_world(&geo_n_obj);
        geo_n.normalize();
        _state.set_geo_normal(geo_n);

        // Shading normal (match Java): interpolate in object space, then transform as a normal.
        let mut shade_n = geo_n;
        match self.normals.interp {
            InterpolationType::NONE | InterpolationType::FACE => {
                // default to geometric normal
            }
            InterpolationType::VERTEX => {
                if let Some(data) = self.normals.data.as_ref() {
                    let i30 = (i0 as usize) * 3;
                    let i31 = (i1 as usize) * 3;
                    let i32 = (i2 as usize) * 3;
                    if i32 + 2 < data.len() {
                        let n_obj = Vector3::new(
                            w * data[i30] + u * data[i31] + v * data[i32],
                            w * data[i30 + 1] + u * data[i31 + 1] + v * data[i32 + 1],
                            w * data[i30 + 2] + u * data[i31 + 2] + v * data[i32 + 2],
                        );
                        shade_n = _state.transform_normal_object_to_world(&n_obj);
                        shade_n.normalize();
                    }
                }
            }
            InterpolationType::FACEVARYING => {
                if let Some(data) = self.normals.data.as_ref() {
                    let idx = (prim_id as usize) * 9;
                    if idx + 8 < data.len() {
                        let n_obj = Vector3::new(
                            w * data[idx] + u * data[idx + 3] + v * data[idx + 6],
                            w * data[idx + 1] + u * data[idx + 4] + v * data[idx + 7],
                            w * data[idx + 2] + u * data[idx + 5] + v * data[idx + 8],
                        );
                        shade_n = _state.transform_normal_object_to_world(&n_obj);
                        shade_n.normalize();
                    }
                }
            }
        }
        _state.set_normal(shade_n);

        // UVs and basis (match Java): compute dpdv from UVs when available.
        let mut basis = OrthoNormalBasis::make_from_w(&shade_n);
        match self.uvs.interp {
            InterpolationType::NONE | InterpolationType::FACE => {
                _state.set_texcoord(0.0, 0.0);
            }
            InterpolationType::VERTEX => {
                if let Some(data) = self.uvs.data.as_ref() {
                    let i20 = (i0 as usize) * 2;
                    let i21 = (i1 as usize) * 2;
                    let i22 = (i2 as usize) * 2;
                    if i22 + 1 < data.len() {
                        let uv00 = data[i20];
                        let uv01 = data[i20 + 1];
                        let uv10 = data[i21];
                        let uv11 = data[i21 + 1];
                        let uv20 = data[i22];
                        let uv21 = data[i22 + 1];
                        _state.set_texcoord(w * uv00 + u * uv10 + v * uv20, w * uv01 + u * uv11 + v * uv21);

                        let du1 = uv00 - uv20;
                        let du2 = uv10 - uv20;
                        let dv1 = uv01 - uv21;
                        let dv2 = uv11 - uv21;
                        let determinant = du1 * dv2 - dv1 * du2;
                        if determinant != 0.0 {
                            let invdet = 1.0 / determinant;
                            let dp1 = Vector3::new(v0p.x - v2p.x, v0p.y - v2p.y, v0p.z - v2p.z);
                            let dp2 = Vector3::new(v1p.x - v2p.x, v1p.y - v2p.y, v1p.z - v2p.z);
                            let dpdv_obj = Vector3::new(
                                (-du2 * dp1.x + du1 * dp2.x) * invdet,
                                (-du2 * dp1.y + du1 * dp2.y) * invdet,
                                (-du2 * dp1.z + du1 * dp2.z) * invdet,
                            );
                            let dpdv = _state.transform_vector_object_to_world(&dpdv_obj);
                            basis = OrthoNormalBasis::make_from_wv(&shade_n, &dpdv);
                        }
                    }
                }
            }
            InterpolationType::FACEVARYING => {
                if let Some(data) = self.uvs.data.as_ref() {
                    let idx = (prim_id as usize) * 6;
                    if idx + 5 < data.len() {
                        let uv00 = data[idx];
                        let uv01 = data[idx + 1];
                        let uv10 = data[idx + 2];
                        let uv11 = data[idx + 3];
                        let uv20 = data[idx + 4];
                        let uv21 = data[idx + 5];
                        _state.set_texcoord(w * uv00 + u * uv10 + v * uv20, w * uv01 + u * uv11 + v * uv21);

                        let du1 = uv00 - uv20;
                        let du2 = uv10 - uv20;
                        let dv1 = uv01 - uv21;
                        let dv2 = uv11 - uv21;
                        let determinant = du1 * dv2 - dv1 * du2;
                        if determinant != 0.0 {
                            let invdet = 1.0 / determinant;
                            let dp1 = Vector3::new(v0p.x - v2p.x, v0p.y - v2p.y, v0p.z - v2p.z);
                            let dp2 = Vector3::new(v1p.x - v2p.x, v1p.y - v2p.y, v1p.z - v2p.z);
                            let dpdv_obj = Vector3::new(
                                (-du2 * dp1.x + du1 * dp2.x) * invdet,
                                (-du2 * dp1.y + du1 * dp2.y) * invdet,
                                (-du2 * dp1.z + du1 * dp2.z) * invdet,
                            );
                            let dpdv = _state.transform_vector_object_to_world(&dpdv_obj);
                            basis = OrthoNormalBasis::make_from_wv(&shade_n, &dpdv);
                        }
                    }
                }
            }
        }
        _state.set_basis(basis);

        // Set shader from per-face list if available
        let shader_idx = self
            .face_shaders
            .get(prim_id as usize)
            .map(|b| *b as usize)
            .unwrap_or(0);
        if let Some(shader) = inst.get_shader(shader_idx) {
            _state.set_shader(Some(shader));
        }
        _state.set_modifier(inst.get_modifier(shader_idx));
    }

    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> {
        None
    }
}

impl TriangleMesh {
    pub fn get_triangle_points(&self, prim_id: i32, out: &mut [Point3; 3]) {
        let (i0, i1, i2) = self.tri_indices(prim_id);
        out[0] = self.get_point(i0);
        out[1] = self.get_point(i1);
        out[2] = self.get_point(i2);
    }
}

impl RenderObject for TriangleMesh {
    fn update(&mut self, pl: &mut crate::core::ParameterList, _api: &mut ITraceAPI) -> bool {
        self.backface_cull = pl.get_boolean("backfaceCull", false);
        let mut updated_topology = false;
        if let Some(triangles) = pl.get_int_array("triangles") {
            self.triangles = triangles;
            updated_topology = true;
        }
        if self.triangles.is_empty() {
            UI::print_error(Module::GEOM, "Unable to update mesh - triangle indices are missing".to_string());
            return false;
        }
        if self.triangles.len() % 3 != 0 {
            UI::print_warning(Module::GEOM, "Triangle index data is not a multiple of 3 - triangles may be missing".to_string());
        }
        pl.set_face_count((self.triangles.len() / 3) as i32);

        if let Some(points) = pl.get_point_array("points") {
            if points.interp != InterpolationType::VERTEX {
                UI::print_error(Module::GEOM, format!("Point interpolation type must be \"vertex\" - was \"{:?}\"", points.interp));
                return false;
            }
            if let Some(data) = points.data.as_ref() {
                self.points = data.clone();
                updated_topology = true;
            }
        }
        if self.points.is_empty() {
            UI::print_error(Module::GEOM, "Unable to update mesh - vertices are missing".to_string());
            return false;
        }
        pl.set_vertex_count((self.points.len() / 3) as i32);
        pl.set_face_vertex_count(self.triangles.len() as i32);

        if let Some(normals) = pl.get_vector_array("normals") {
            self.normals = normals;
        }
        if let Some(uvs) = pl.get_texcoord_array("uvs") {
            self.uvs = uvs;
        }
        if let Some(face_shaders) = pl.get_int_array("faceshaders") {
            if face_shaders.len() == self.triangles.len() / 3 {
                self.face_shaders = face_shaders.iter().map(|v| *v as u8).collect();
            }
        }

        if updated_topology {
            // nothing else to do; acceleration built by Geometry on demand
        }
        true
    }
}
