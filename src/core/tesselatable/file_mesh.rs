use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::core::{InterpolationType, ParameterList, PrimitiveList, RenderObject, Tesselatable, TriangleMesh};
use crate::core::shader::UberShader;
use crate::math::{BoundingBox, Matrix4, Point3, Vector3};
use crate::system::{Memory, Module, UI};
use crate::ITraceAPI;

#[derive(Clone, Debug, Default)]
struct MtlMaterial {
    kd: Option<[f32; 3]>,
    ks: Option<[f32; 3]>,
    ns: Option<f32>,
    map_kd: Option<String>,
    map_ks: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct ObjParsed {
    verts: Vec<f32>,
    tris: Vec<i32>,
    uvs: Vec<f32>,
    face_shaders: Vec<i32>,
    material_names: Vec<String>, // index -> name
    mtl_libs: Vec<String>,
}

fn obj_index_to_zero_based(idx: i32, len: i32) -> Option<i32> {
    if idx == 0 {
        return None;
    }
    // OBJ indices are 1-based; negative indices are relative to the end.
    let i = if idx > 0 { idx - 1 } else { len + idx };
    if i < 0 || i >= len {
        None
    } else {
        Some(i)
    }
}

fn mtl_sanitize_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else if ch.is_whitespace() || ch == ':' || ch == '/' || ch == '\\' {
            out.push('_');
        }
    }
    if out.is_empty() {
        "material".to_string()
    } else {
        out
    }
}

#[derive(Clone)]
pub struct FileMesh {
    filename: Option<String>,
    smooth_normals: bool,
    parsed_obj: Arc<Mutex<Option<ObjParsed>>>,
}

impl Default for FileMesh {
    fn default() -> Self {
        Self {
            filename: None,
            smooth_normals: false,
            parsed_obj: Arc::new(Mutex::new(None)),
        }
    }
}

impl FileMesh {
        fn parse_obj(&self, path: &Path) -> io::Result<ObjParsed> {
            let file = File::open(path)?;
            let reader = BufReader::new(file);
            let mut verts: Vec<f32> = Vec::new();
            let mut vt: Vec<(f32, f32)> = Vec::new();
            let mut tris: Vec<i32> = Vec::new();
            let mut uvs: Vec<f32> = Vec::new();
            let mut skipped_faces: u64 = 0;

            let mut mtl_libs: Vec<String> = Vec::new();
            let mut material_names: Vec<String> = vec!["default".to_string()];
            let mut material_to_index: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
            material_to_index.insert("default".to_string(), 0);
            let mut current_mat: i32 = 0;
            let mut face_shaders: Vec<i32> = Vec::new();

            #[derive(Clone, Copy)]
            struct FaceVert {
                vi: i32,
                ti: Option<i32>,
            }

            for (idx, line_res) in reader.lines().enumerate() {
                let line = line_res?;
                if line.starts_with("v ") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 4 {
                        verts.push(parts[1].parse().unwrap_or(0.0));
                        verts.push(parts[2].parse().unwrap_or(0.0));
                        verts.push(parts[3].parse().unwrap_or(0.0));
                    }
                } else if line.starts_with("vt ") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 3 {
                        let u = parts[1].parse().unwrap_or(0.0);
                        let v = parts[2].parse().unwrap_or(0.0);
                        vt.push((u, v));
                    }
                } else if line.starts_with("mtllib ") {
                    let rest = line[7..].trim();
                    if !rest.is_empty() {
                        for tok in rest.split_whitespace() {
                            mtl_libs.push(tok.to_string());
                        }
                    }
                } else if line.starts_with("usemtl ") {
                    let rest = line[7..].trim();
                    if rest.is_empty() {
                        current_mat = 0;
                    } else if let Some(&mid) = material_to_index.get(rest) {
                        current_mat = mid;
                    } else {
                        let mid = material_names.len() as i32;
                        material_names.push(rest.to_string());
                        material_to_index.insert(rest.to_string(), mid);
                        current_mat = mid;
                    }
                } else if line.starts_with("f ") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    let num_verts = (verts.len() / 3) as i32;
                    let num_vt = vt.len() as i32;
                    let mut face: Vec<FaceVert> = Vec::with_capacity(parts.len().saturating_sub(1));

                    for p in parts.iter().skip(1) {
                        let mut split = p.split('/');
                        let v_raw = split.next().unwrap_or("");
                        let vt_raw = split.next().unwrap_or("");
                        let Ok(v) = v_raw.parse::<i32>() else { continue };
                        let Some(vi) = obj_index_to_zero_based(v, num_verts) else { continue };

                        let ti = if !vt_raw.is_empty() {
                            vt_raw.parse::<i32>().ok().and_then(|t| obj_index_to_zero_based(t, num_vt))
                        } else {
                            None
                        };
                        face.push(FaceVert { vi, ti });
                    }

                    if face.len() < 3 {
                        if !face.is_empty() {
                            skipped_faces += 1;
                        }
                        continue;
                    }
                    if face.iter().any(|fv| fv.vi < 0 || fv.vi >= num_verts) {
                        skipped_faces += 1;
                        continue;
                    }

                    // Triangulate polygon fan: (0, i, i+1)
                    for i in 1..(face.len() - 1) {
                        let a = face[0];
                        let b = face[i];
                        let c = face[i + 1];
                        tris.extend_from_slice(&[a.vi, b.vi, c.vi]);
                        face_shaders.push(current_mat);

                        // Facevarying UVs (one per emitted triangle vertex)
                        for fv in [a, b, c] {
                            if let Some(ti) = fv.ti {
                                let (u, v) = vt.get(ti as usize).copied().unwrap_or((0.0, 0.0));
                                uvs.push(u);
                                uvs.push(v);
                            } else {
                                uvs.push(0.0);
                                uvs.push(0.0);
                            }
                        }
                    }

                    if (idx + 1) % 100000 == 0 {
                        UI::print_info(Module::GEOM, format!("OBJ -   * Parsed {:7} lines ...", idx + 1));
                    }
                }
            }

            if skipped_faces > 0 {
                UI::print_warning(
                    Module::GEOM,
                    format!("OBJ -   * Skipped {skipped_faces} faces (invalid indices or unsupported polygon size)"),
                );
            }

            if vt.is_empty() {
                uvs.clear();
            }

            Ok(ObjParsed {
                verts,
                tris,
                uvs,
                face_shaders,
                material_names,
                mtl_libs,
            })
        }

    fn generate(
        &self,
        tris: Vec<i32>,
        verts: Vec<f32>,
        smooth: bool,
        face_shaders: Option<Vec<i32>>,
        facevarying_uvs: Option<Vec<f32>>,
    ) -> Option<Box<dyn PrimitiveList>> {
        let mut pl = ParameterList::new();
        pl.add_integer_array("triangles", tris.clone());
        pl.add_points("points", InterpolationType::VERTEX, verts.clone());

        if let Some(fs) = face_shaders {
            if !fs.is_empty() {
                pl.add_integer_array("faceshaders", fs);
            }
        }
        if let Some(uvs) = facevarying_uvs {
            if !uvs.is_empty() {
                pl.add_texcoords("uvs", InterpolationType::FACEVARYING, uvs);
            }
        }

        if smooth {
            let mut normals = vec![0.0f32; verts.len()];
            let mut p0 = Point3::default();
            let mut p1 = Point3::default();
            let mut p2 = Point3::default();
            let num_verts = (verts.len() / 3) as i32;
            for tri in (0..tris.len()).step_by(3) {
                let i0 = tris[tri];
                let i1 = tris[tri + 1];
                let i2 = tris[tri + 2];
                if i0 < 0 || i1 < 0 || i2 < 0 || i0 >= num_verts || i1 >= num_verts || i2 >= num_verts {
                    continue;
                }
                let v0 = i0 as usize;
                let v1 = i1 as usize;
                let v2 = i2 as usize;
                p0.set(verts[3 * v0], verts[3 * v0 + 1], verts[3 * v0 + 2]);
                p1.set(verts[3 * v1], verts[3 * v1 + 1], verts[3 * v1 + 2]);
                p2.set(verts[3 * v2], verts[3 * v2 + 1], verts[3 * v2 + 2]);
                let n = Point3::normal(&p0, &p1, &p2);
                for v in [v0, v1, v2] {
                    normals[3 * v] += n.x;
                    normals[3 * v + 1] += n.y;
                    normals[3 * v + 2] += n.z;
                }
            }
            for chunk in normals.chunks_exact_mut(3) {
                let mut n = Vector3::default();
                n.set(chunk[0], chunk[1], chunk[2]);
                n.normalize();
                chunk[0] = n.x;
                chunk[1] = n.y;
                chunk[2] = n.z;
            }
            pl.add_vectors("normals", InterpolationType::VERTEX, normals);
        }

        let mut mesh = TriangleMesh::default();
        let mut api = ITraceAPI::new();
        if mesh.update(&mut pl, &mut api) {
            return Some(Box::new(mesh));
        }
        None
    }

    fn parse_mtl_file(path: &Path) -> io::Result<std::collections::HashMap<String, MtlMaterial>> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let mut materials: std::collections::HashMap<String, MtlMaterial> = std::collections::HashMap::new();
        let mut current_name: Option<String> = None;

        for line_res in reader.lines() {
            let mut line = line_res?;
            if let Some(hash) = line.find('#') {
                line.truncate(hash);
            }
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let mut it = line.split_whitespace();
            let Some(key) = it.next() else { continue };
            match key {
                "newmtl" => {
                    let name = it.collect::<Vec<_>>().join(" ");
                    if !name.is_empty() {
                        current_name = Some(name.clone());
                        materials.entry(name).or_insert_with(MtlMaterial::default);
                    }
                }
                "Kd" | "Ks" => {
                    let Some(name) = current_name.as_ref() else { continue };
                    let mut parse3 = || -> Option<[f32; 3]> {
                        let a = it.next()?.parse::<f32>().ok()?;
                        let b = it.next()?.parse::<f32>().ok()?;
                        let c = it.next()?.parse::<f32>().ok()?;
                        Some([a, b, c])
                    };
                    if let Some(v) = parse3() {
                        let m = materials.entry(name.clone()).or_insert_with(MtlMaterial::default);
                        if key == "Kd" {
                            m.kd = Some(v);
                        } else {
                            m.ks = Some(v);
                        }
                    }
                }
                "Ns" => {
                    let Some(name) = current_name.as_ref() else { continue };
                    if let Some(v) = it.next().and_then(|s| s.parse::<f32>().ok()) {
                        let m = materials.entry(name.clone()).or_insert_with(MtlMaterial::default);
                        m.ns = Some(v);
                    }
                }
                "map_Kd" | "map_Ks" => {
                    let Some(name) = current_name.as_ref() else { continue };
                    // MTL map lines can include options; treat the last token as the filename.
                    let tokens: Vec<&str> = it.collect();
                    if let Some(last) = tokens.last() {
                        let m = materials.entry(name.clone()).or_insert_with(MtlMaterial::default);
                        if key == "map_Kd" {
                            m.map_kd = Some((*last).to_string());
                        } else {
                            m.map_ks = Some((*last).to_string());
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(materials)
    }

    fn register_mtl_shaders(&self, api: &mut ITraceAPI, obj_path: &Path, parsed: &ObjParsed) {
        let Some(geom_name) = api.current_object_name().map(|s| s.to_string()) else {
            return;
        };

        if parsed.material_names.is_empty() {
            return;
        }

        let base_dir = obj_path.parent();
        let mut all_materials: std::collections::HashMap<String, MtlMaterial> = std::collections::HashMap::new();

        for lib in parsed.mtl_libs.iter() {
            let resolved: PathBuf = api.resolve_include_path(base_dir, lib);
            match Self::parse_mtl_file(&resolved) {
                Ok(map) => {
                    for (k, v) in map {
                        all_materials.insert(k, v);
                    }
                }
                Err(err) => {
                    UI::print_warning(Module::GEOM, format!("MTL - unable to read '{}' ({})", resolved.display(), err));
                }
            }
        }

        let mut shader_names: Vec<String> = Vec::with_capacity(parsed.material_names.len());

        for mtl_name in parsed.material_names.iter() {
            let mat = all_materials.get(mtl_name).cloned().unwrap_or_default();
            let shader_name = format!("{}_{}", mtl_sanitize_name(&geom_name), mtl_sanitize_name(mtl_name));

            let mut shader = UberShader::default();
            let mut pl = ParameterList::new();

            let kd = mat.kd.unwrap_or([0.8, 0.8, 0.8]);
            let ks = mat.ks.unwrap_or([0.0, 0.0, 0.0]);
            let _ = pl.add_color_from_data("diffuse", Some(crate::image::ColorFactory::get_internal_colorspace()), &kd);
            let _ = pl.add_color_from_data("specular", Some(crate::image::ColorFactory::get_internal_colorspace()), &ks);

            if let Some(map) = mat.map_kd.as_ref() {
                pl.add_string("diffuse.texture", map);
                pl.add_float("diffuse.blend", 1.0);
            }
            if let Some(map) = mat.map_ks.as_ref() {
                pl.add_string("specular.texture", map);
                pl.add_float("specular.blend", 1.0);
            }
            if let Some(ns) = mat.ns {
                if ns > 0.0 {
                    let gloss = (2.0 / ns).clamp(0.0, 1.0);
                    pl.add_float("glossyness", gloss);
                }
            }

            if shader.update(&mut pl, api) {
                let arc: Arc<dyn crate::core::Shader> = Arc::new(shader);
                api.register_shader(shader_name.clone(), arc);
                shader_names.push(shader_name);
            }
        }

        if !shader_names.is_empty() {
            api.register_geometry_default_shaders(&geom_name, shader_names);
        }
    }

    fn read_ra3(&self, path: &Path) -> io::Result<Option<Box<dyn PrimitiveList>>> {
        UI::print_info(Module::GEOM, format!("RA3 - Reading geometry: \"{}\" ...", path.display()));
        let mut file = File::open(path)?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        if buf.len() < 8 {
            UI::print_error(Module::GEOM, "RA3 - file too small".to_string());
            return Ok(None);
        }
        let num_verts = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        let num_tris = i32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
        UI::print_info(Module::GEOM, format!("RA3 -   * Reading {} vertices ...", num_verts));
        let mut verts = vec![0.0f32; num_verts * 3];
        for i in 0..verts.len() {
            let off = 8 + i * 4;
            if off + 4 > buf.len() {
                return Ok(None);
            }
            verts[i] = f32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
        }
        UI::print_info(Module::GEOM, format!("RA3 -   * Reading {} triangles ...", num_tris));
        let mut tris = vec![0i32; num_tris * 3];
        let base = 8 + verts.len() * 4;
        for i in 0..tris.len() {
            let off = base + i * 4;
            if off + 4 > buf.len() {
                return Ok(None);
            }
            tris[i] = i32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
        }
        UI::print_info(Module::GEOM, "RA3 -   * Creating mesh ...".to_string());
        Ok(self.generate(tris, verts, self.smooth_normals, None, None))
    }

    fn read_obj(&self, path: &Path) -> io::Result<Option<Box<dyn PrimitiveList>>> {
        UI::print_info(Module::GEOM, format!("OBJ - Reading geometry: \"{}\" ...", path.display()));
        let parsed = self.parse_obj(path)?;
        UI::print_info(Module::GEOM, "OBJ -   * Creating mesh ...".to_string());
        let uvs_opt = if parsed.uvs.is_empty() { None } else { Some(parsed.uvs.clone()) };
        let fs_opt = if parsed.face_shaders.is_empty() { None } else { Some(parsed.face_shaders.clone()) };
        Ok(self.generate(parsed.tris, parsed.verts, self.smooth_normals, fs_opt, uvs_opt))
    }

    fn read_stl(&self, path: &Path) -> io::Result<Option<Box<dyn PrimitiveList>>> {
        UI::print_info(Module::GEOM, format!("STL - Reading geometry: \"{}\" ...", path.display()));
        let mut file = File::open(path)?;
        let mut header = [0u8; 84];
        file.read_exact(&mut header)?;
        let num_tris = u32::from_le_bytes([header[80], header[81], header[82], header[83]]) as usize;
        UI::print_info(Module::GEOM, format!("STL -   * Reading {} triangles ...", num_tris));
        let filesize = file.metadata()?.len();
        let expected = 84 + 50 * num_tris as u64;
        if filesize != expected {
            UI::print_warning(
                Module::GEOM,
                format!(
                    "STL - Size of file mismatch (expecting {}, found {})",
                    Memory::bytes_to_string(expected.try_into().unwrap_or(0)),
                    Memory::bytes_to_string(filesize.try_into().unwrap_or(0)),
                ),
            );
            return Ok(None);
        }
        let mut tris = Vec::with_capacity(num_tris * 3);
        let mut verts = Vec::with_capacity(num_tris * 9);
        let mut buf = [0u8; 50];
        for i in 0..num_tris {
            file.read_exact(&mut buf)?; // normal + verts + attr
            for j in 0..3 {
                tris.push((3 * i + j) as i32);
                let off = 12 + j * 12;
                verts.push(f32::from_le_bytes([buf[off], buf[off+1], buf[off+2], buf[off+3]]));
                verts.push(f32::from_le_bytes([buf[off+4], buf[off+5], buf[off+6], buf[off+7]]));
                verts.push(f32::from_le_bytes([buf[off+8], buf[off+9], buf[off+10], buf[off+11]]));
            }
            if (i + 1) % 100000 == 0 {
                UI::print_info(Module::GEOM, format!("STL -   * Parsed {:7} triangles ...", i + 1));
            }
        }
        UI::print_info(Module::GEOM, "STL -   * Creating mesh ...".to_string());
        if self.smooth_normals {
            UI::print_warning(Module::GEOM, "STL - format does not support shared vertices - normal smoothing disabled".to_string());
        }
        Ok(self.generate(tris, verts, false, None, None))
    }
}

impl Tesselatable for FileMesh {
    fn tesselate(&self) -> Option<Box<dyn PrimitiveList>> {
        let filename = self.filename.as_ref()?;
        let path = Path::new(filename);

        // If update() parsed OBJ already (to register shaders), use that cached data.
        if let Ok(mut guard) = self.parsed_obj.lock() {
            if let Some(parsed) = guard.take() {
                let uvs_opt = if parsed.uvs.is_empty() { None } else { Some(parsed.uvs) };
                let fs_opt = if parsed.face_shaders.is_empty() { None } else { Some(parsed.face_shaders) };
                return self.generate(parsed.tris, parsed.verts, self.smooth_normals, fs_opt, uvs_opt);
            }
        }

        if let Some(ext) = path.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()) {
            match ext.as_str() {
                "ra3" => self.read_ra3(path).ok().flatten(),
                "obj" => self.read_obj(path).ok().flatten(),
                "stl" => self.read_stl(path).ok().flatten(),
                _ => {
                    UI::print_warning(Module::GEOM, format!("Unable to read mesh file \"{}\" - unrecognized format", filename));
                    None
                }
            }
        } else {
            UI::print_warning(Module::GEOM, format!("Unable to read mesh file \"{}\" - unrecognized format", filename));
            None
        }
    }

    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> {
        None // force build to load mesh and compute bounds
    }
}

impl RenderObject for FileMesh {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        if let Some(f) = pl.get_optional_string("filename") {
            let resolved = api.resolve_include_path(None, &f);
            self.filename = Some(resolved.to_string_lossy().to_string());
        }
        self.smooth_normals = pl.get_boolean("smooth_normals", self.smooth_normals);

        // If this is an OBJ, eagerly parse materials and register shaders so instances can auto-attach.
        if let Some(filename) = self.filename.as_ref() {
            let path = Path::new(filename);
            if path.extension().and_then(|e| e.to_str()).map(|s| s.eq_ignore_ascii_case("obj")).unwrap_or(false) {
                match self.parse_obj(path) {
                    Ok(parsed) => {
                        *self.parsed_obj.lock().unwrap() = Some(parsed.clone());
                        self.register_mtl_shaders(api, path, &parsed);
                    }
                    Err(err) => {
                        UI::print_warning(Module::GEOM, format!("OBJ - unable to read '{}' ({})", path.display(), err));
                    }
                }
            }
        }
        self.filename.is_some()
    }
}