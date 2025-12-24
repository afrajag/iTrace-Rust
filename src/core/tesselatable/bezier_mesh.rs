use crate::core::{InterpolationType, ParameterList, PrimitiveList, RenderObject, Tesselatable, TriangleMesh};
use crate::math::{BoundingBox, Matrix4, Point3, Vector3};
use crate::system::{Module, UI};
use crate::ITraceAPI;

/// Bicubic Bezier patch mesh generator (triangulated output).
#[derive(Clone, Default)]
pub struct BezierMesh {
    subdivs: i32,
    smooth: bool,
    quads: bool,
    patches: Option<Vec<[f32; 48]>>, // 16 control points * 3 components
}

impl BezierMesh {
    pub fn new_with_patches(patches: Vec<[f32; 48]>) -> Self {
        Self { subdivs: 8, smooth: true, quads: false, patches: Some(patches) }
    }

    pub fn set_patches(&mut self, patches: Vec<[f32; 48]>) {
        self.patches = Some(patches);
    }

    fn bernstein(u: f32) -> [f32; 4] {
        let i = 1.0 - u;
        [i * i * i, 3.0 * u * i * i, 3.0 * u * u * i, u * u * u]
    }

    fn bernstein_deriv(u: f32, smooth: bool) -> Option<[f32; 4]> {
        if !smooth {
            return None;
        }
        let i = 1.0 - u;
        Some([
            3.0 * (0.0 - i * i),
            3.0 * (i * i - 2.0 * u * i),
            3.0 * (2.0 * u * i - u * u),
            3.0 * (u * u - 0.0),
        ])
    }

    fn patch_point(
        _u: f32,
        _v: f32,
        ctrl: &[f32; 48],
        bu: &[f32; 4],
        bv: &[f32; 4],
        bdu: Option<&[f32; 4]>,
        bdv: Option<&[f32; 4]>,
        out_p: &mut Point3,
        out_n: Option<&mut Vector3>,
    ) {
        let mut px = 0.0;
        let mut py = 0.0;
        let mut pz = 0.0;
        for i in 0..4 {
            for j in 0..4 {
                let idx = 3 * (i * 4 + j);
                let scale = bu[j] * bv[i];
                px += ctrl[idx] * scale;
                py += ctrl[idx + 1] * scale;
                pz += ctrl[idx + 2] * scale;
            }
        }
        out_p.x = px;
        out_p.y = py;
        out_p.z = pz;

        if let (Some(n), Some(bdu), Some(bdv)) = (out_n, bdu, bdv) {
            let mut dpdu = Vector3::default();
            let mut dpdv = Vector3::default();
            for i in 0..4 {
                for j in 0..4 {
                    let idx = 3 * (i * 4 + j);
                    let scale_u = bdu[j] * bv[i];
                    dpdu.x += ctrl[idx] * scale_u;
                    dpdu.y += ctrl[idx + 1] * scale_u;
                    dpdu.z += ctrl[idx + 2] * scale_u;
                    let scale_v = bu[j] * bdv[i];
                    dpdv.x += ctrl[idx] * scale_v;
                    dpdv.y += ctrl[idx + 1] * scale_v;
                    dpdv.z += ctrl[idx + 2] * scale_v;
                }
            }
            // surface normal = dp/du x dp/dv
            n.x = dpdu.y * dpdv.z - dpdu.z * dpdv.y;
            n.y = dpdu.z * dpdv.x - dpdu.x * dpdv.z;
            n.z = dpdu.x * dpdv.y - dpdu.y * dpdv.x;
        }
    }

    fn build_from_grid(&mut self, pl: &mut ParameterList) -> bool {
        let nu = pl.get_int("nu", 0);
        let nv = pl.get_int("nv", 0);
        pl.set_vertex_count(nu * nv);
        let uwrap = pl.get_boolean("uwrap", false);
        let vwrap = pl.get_boolean("vwrap", false);
        let points = pl.get_point_array("points");
        if let Some(points) = points {
            if points.interp != InterpolationType::VERTEX {
                UI::print_error(Module::GEOM, "BezierMesh points must have VERTEX interpolation".to_string());
                return false;
            }
            let data = match points.data {
                Some(ref d) => d,
                None => {
                    UI::print_error(Module::GEOM, "BezierMesh points missing data".to_string());
                    return false;
                }
            };
            let nu_size = nu.max(0) as usize;
            let nv_size = nv.max(0) as usize;
            let num_u_patches = if uwrap { nu_size / 3 } else { (nu_size.saturating_sub(4)) / 3 + 1 };
            let num_v_patches = if vwrap { nv_size / 3 } else { (nv_size.saturating_sub(4)) / 3 + 1 };
            if num_u_patches < 1 || num_v_patches < 1 {
                UI::print_error(Module::GEOM, "Invalid number of patches for bezier mesh - ignoring".to_string());
                return false;
            }
            let mut patches = Vec::with_capacity(num_u_patches * num_v_patches);
            for v in 0..num_v_patches {
                for u in 0..num_u_patches {
                    let mut patch = [0.0f32; 48];
                    let up = u * 3;
                    let vp = v * 3;
                    for pv in 0..4 {
                        for pu in 0..4 {
                            let mesh_u = (up + pu) % nu_size;
                            let mesh_v = (vp + pv) % nv_size;
                            let src = 3 * (mesh_u + nu_size * mesh_v);
                            let dst = 3 * (pv * 4 + pu) as usize;
                            patch[dst] = data[src];
                            patch[dst + 1] = data[src + 1];
                            patch[dst + 2] = data[src + 2];
                        }
                    }
                    patches.push(patch);
                }
            }
            self.patches = Some(patches);
        }
        true
    }
}

impl Tesselatable for BezierMesh {
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>> {
        let patches = self.patches.as_ref()?;
        if self.subdivs < 1 {
            UI::print_error(Module::GEOM, "Invalid subdivisions for bezier mesh - ignoring".to_string());
            return None;
        }

        let verts_per_patch = (self.subdivs as usize + 1) * (self.subdivs as usize + 1);
        let total_verts = patches.len() * verts_per_patch;
        let mut vertices = vec![0.0f32; total_verts * 3];
        let mut uvs = vec![0.0f32; total_verts * 2];
        let mut normals = if self.smooth { Some(vec![0.0f32; total_verts * 3]) } else { None };
        let tris_per_patch = (self.subdivs as usize) * (self.subdivs as usize) * if self.quads { 4 } else { 6 };
        let mut indices = vec![0i32; patches.len() * tris_per_patch];

        let step = 1.0f32 / (self.subdivs as f32);
        let vstride = self.subdivs as usize + 1;
        let mut vidx = 0usize;
        let mut pidx = 0usize;
        let mut p = Point3::default();
        let mut n = Vector3::default();
        for patch in patches {
            for i in 0..=self.subdivs as usize {
                let u = i as f32 * step;
                let bu = Self::bernstein(u);
                let bdu = Self::bernstein_deriv(u, self.smooth);
                for j in 0..=self.subdivs as usize {
                    let v = j as f32 * step;
                    let bv = Self::bernstein(v);
                    let bdv = Self::bernstein_deriv(v, self.smooth);
                    let dst = vidx + (i * vstride + j) * 3;
                    Self::patch_point(u, v, patch, &bu, &bv, bdu.as_ref(), bdv.as_ref(), &mut p, normals.as_mut().map(|_| &mut n));
                    vertices[dst] = p.x;
                    vertices[dst + 1] = p.y;
                    vertices[dst + 2] = p.z;
                    let uv_dst = (vidx / 3 + i * vstride + j) * 2;
                    uvs[uv_dst] = u;
                    uvs[uv_dst + 1] = v;
                    if let (Some(normals), Some(_)) = (normals.as_mut(), bdu) {
                        normals[dst] = n.x;
                        normals[dst + 1] = n.y;
                        normals[dst + 2] = n.z;
                    }
                }
            }

            // indices
            let vbase = vidx / 3;
            for i in 0..self.subdivs as usize {
                for j in 0..self.subdivs as usize {
                    let v00 = (i + 0) * vstride + (j + 0);
                    let v10 = (i + 1) * vstride + (j + 0);
                    let v01 = (i + 0) * vstride + (j + 1);
                    let v11 = (i + 1) * vstride + (j + 1);
                    if self.quads {
                        // convert quads to tris for TriangleMesh
                        indices[pidx] = (vbase + v00) as i32;
                        indices[pidx + 1] = (vbase + v10) as i32;
                        indices[pidx + 2] = (vbase + v01) as i32;
                        indices[pidx + 3] = (vbase + v10) as i32;
                        indices[pidx + 4] = (vbase + v11) as i32;
                        indices[pidx + 5] = (vbase + v01) as i32;
                        pidx += 6;
                    } else {
                        indices[pidx] = (vbase + v00) as i32;
                        indices[pidx + 1] = (vbase + v10) as i32;
                        indices[pidx + 2] = (vbase + v01) as i32;
                        indices[pidx + 3] = (vbase + v10) as i32;
                        indices[pidx + 4] = (vbase + v11) as i32;
                        indices[pidx + 5] = (vbase + v01) as i32;
                        pidx += 6;
                    }
                }
            }
            vidx += vstride * vstride * 3;
        }

        // Build mesh parameters
        let mut pl = ParameterList::new();
        pl.add_points("points", InterpolationType::VERTEX, vertices);
        pl.add_integer_array("triangles", indices);
        pl.add_texcoords("uvs", InterpolationType::VERTEX, uvs);
        if let Some(normals) = normals {
            pl.add_vectors("normals", InterpolationType::VERTEX, normals);
        }
        let mut mesh = TriangleMesh::default();
        let mut api = ITraceAPI::new();
        if mesh.update(&mut pl, &mut api) {
            return Some(Box::new(mesh));
        }
        None
    }

    fn get_world_bounds(&self, o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        let patches = self.patches.as_ref()?;
        let mut bounds = BoundingBox::default();
        for patch in patches {
            for chunk in patch.chunks_exact(3) {
                let p = Point3::new(chunk[0], chunk[1], chunk[2]);
                match o2w {
                    Some(m) => bounds.include_point(&m.transform_p(&p)),
                    None => bounds.include_point(&p),
                }
            }
        }
        Some(bounds)
    }
}

impl RenderObject for BezierMesh {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.subdivs = pl.get_int("subdivs", self.subdivs).max(1);
        self.smooth = pl.get_boolean("smooth", self.smooth);
        self.quads = pl.get_boolean("quads", self.quads);
        // Build patches from control grid if provided
        let _ = self.build_from_grid(pl);
        if self.patches.is_none() {
            UI::print_error(Module::GEOM, "No patch data present in bezier mesh - ignoring".to_string());
            return false;
        }
        true
    }
}