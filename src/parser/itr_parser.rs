use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde_yaml::{Mapping, Value};

use crate::core::{InterpolationType, SceneParser};
use crate::image::Color;
use crate::math::{Matrix4, Point2, Point3, Vector3};
use crate::plugin_registry::PluginRegistry;
use crate::system::{Module, UI};
use crate::ITraceAPI;

#[derive(Debug, Deserialize)]
struct ItrDocument {
    name: Option<String>,
    image: Option<Value>,
    texture_path: Option<Vec<String>>,
    include_path: Option<Vec<String>>,
    include: Option<Vec<String>>,
    scene: Option<Vec<ItrNode>>,
}

#[derive(Debug, Deserialize)]
struct ItrNode {
    #[serde(rename = "type")]
    node_type: String,
    values: Option<Value>,
}

#[derive(Default)]
pub struct ItrParser;

impl SceneParser for ItrParser {
    fn parse(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        let path = Path::new(filename);
        let base_dir = path.parent();

        if let Some(dir) = base_dir.and_then(|p| p.to_str()) {
            api.searchpath("include", dir);
            api.searchpath("texture", dir);
        }

        let text = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                UI::print_error(Module::API, format!("Unable to read {}: {}", filename, e));
                return false;
            }
        };

        let doc: ItrDocument = match serde_yaml::from_str(&text) {
            Ok(d) => d,
            Err(e) => {
                UI::print_error(Module::API, format!("Failed to parse YAML {}: {}", filename, e));
                return false;
            }
        };

        // Search paths first.
        if let Some(paths) = doc.include_path {
            for p in paths {
                api.searchpath("include", &p);
            }
        }
        if let Some(paths) = doc.texture_path {
            for p in paths {
                api.searchpath("texture", &p);
            }
        }

        // Options (image) before objects.
        if let Some(img) = doc.image.as_ref() {
            if !apply_image_options(api, img) {
                return false;
            }
        }

        // Includes before local scene.
        if let Some(includes) = doc.include {
            for inc in includes {
                if !api.include_with_base(base_dir, &inc) {
                    UI::print_error(Module::API, format!("Failed to include '{}'", inc));
                    return false;
                }
            }
        }

        if let Some(nodes) = doc.scene {
            for node in nodes {
                if !apply_node(api, &node) {
                    let scene_name = doc.name.as_deref().unwrap_or("<unnamed>");
                    UI::print_error(Module::API, format!("Failed while parsing '{}' (scene: {})", filename, scene_name));
                    return false;
                }
            }
        }

        true
    }
}

fn apply_image_options(api: &mut ITraceAPI, img: &Value) -> bool {
    let Some(map) = img.as_mapping() else { return true; };

    for (k, v) in map {
        let Some(key) = k.as_str() else { continue; };
        match key {
            "resolutionX" | "resolutionY" | "threads" => {
                if let Some(i) = as_i32(v) {
                    api.parameter_int(key, i);
                }
            }
            "aaMin" => if let Some(i) = as_i32(v) { api.parameter_int("aa.min", i); },
            "aaMax" => if let Some(i) = as_i32(v) { api.parameter_int("aa.max", i); },
            "aaSamples" => if let Some(i) = as_i32(v) { api.parameter_int("aa.samples", i); },
            "aaContrast" => if let Some(f) = as_f32(v) { api.parameter_float("aa.contrast", f); },
            "aaJitter" => if let Some(b) = v.as_bool() { api.parameter_bool("aa.jitter", b); },
            "aaCache" => if let Some(b) = v.as_bool() { api.parameter_bool("aa.cache", b); },
            "sampler" => if let Some(s) = v.as_str() { api.parameter_string("sampler", s); },
            "filter" => if let Some(s) = v.as_str() { api.parameter_string("filter", s); },
            other => {
                let _ = apply_scalar(api, other, v);
            }
        }
    }

    api.options("::options")
}

fn apply_node(api: &mut ITraceAPI, node: &ItrNode) -> bool {
    let raw_type = node.node_type.trim();
    let mut ty = raw_type.to_ascii_lowercase();

    // Optional namespace prefix to disambiguate collisions:
    //   shader:diffuse, camera:pinhole, light:sphere, geom:sphere, modifier:bump
    // If present, we only consult the plugin registry for that category.
    let (ns, ty_rest) = ty
        .split_once(':')
        .map(|(a, b)| (Some(a.trim().to_string()), b.trim().to_string()))
        .unwrap_or((None, ty.clone()));
    ty = ty_rest;

    if let Some(stripped) = ty.strip_suffix("_shader") {
        ty = stripped.to_string();
    }
    if let Some(stripped) = ty.strip_suffix("_modifier") {
        ty = stripped.to_string();
    }

    let values = node.values.as_ref();

    if ty == "instance" {
        return apply_instance(api, values, None);
    }

    if let Some(ns) = ns.as_deref() {
        return match ns {
            "shader" => apply_object(api, ObjectKind::Shader, &ty, values),
            "modifier" => apply_object(api, ObjectKind::Modifier, &ty, values),
            "light" => apply_object(api, ObjectKind::Light, &ty, values),
            "camera" => apply_object(api, ObjectKind::Camera, &ty, values),
            "geom" | "geometry" | "tesselatable" | "primitive" => apply_geometry(api, &ty, values),
            other => {
                UI::print_warning(Module::API, format!("Unknown .itr node namespace '{}' (type '{}')", other, raw_type));
                false
            }
        };
    }

    if PluginRegistry::shader_plugins().lock().unwrap().has_type(&ty) {
        return apply_object(api, ObjectKind::Shader, &ty, values);
    }
    if PluginRegistry::modifier_plugins().lock().unwrap().has_type(&ty) {
        return apply_object(api, ObjectKind::Modifier, &ty, values);
    }
    if PluginRegistry::light_source_plugins().lock().unwrap().has_type(&ty) {
        return apply_object(api, ObjectKind::Light, &ty, values);
    }
    if PluginRegistry::camera_lens_plugins().lock().unwrap().has_type(&ty) {
        return apply_object(api, ObjectKind::Camera, &ty, values);
    }
    if PluginRegistry::tesselatable_plugins().lock().unwrap().has_type(&ty)
        || PluginRegistry::primitive_plugins().lock().unwrap().has_type(&ty)
    {
        return apply_geometry(api, &ty, values);
    }

    UI::print_warning(Module::API, format!("Unknown .itr node type '{}'", raw_type));
    false
}

#[derive(Copy, Clone)]
enum ObjectKind {
    Shader,
    Modifier,
    Light,
    Camera,
}

fn apply_object(api: &mut ITraceAPI, kind: ObjectKind, object_type: &str, values: Option<&Value>) -> bool {
    let Some(map) = values.and_then(|v| v.as_mapping()) else {
        UI::print_error(Module::API, format!("{} '{}' missing values", kind_name(kind), object_type));
        return false;
    };

    let Some(name) = required_name(map, kind_name(kind)) else { return false; };

     // Camera convenience: allow specifying eye/target/up instead of an explicit transform.
     // This matches the common `look_at(eye,target,up)` convention used to build `transform`.
     if matches!(kind, ObjectKind::Camera)
         && !map.contains_key(&Value::String("transform".to_string()))
     {
         let eye_v = map.get(&Value::String("eye".to_string())).and_then(parse_xyz);
         let target_v = map.get(&Value::String("target".to_string())).and_then(parse_xyz);
         let up_v = map.get(&Value::String("up".to_string())).and_then(parse_xyz);
         if let (Some((ex, ey, ez)), Some((tx, ty, tz)), Some((ux, uy, uz))) = (eye_v, target_v, up_v) {
             let eye = Point3::new(ex, ey, ez);
             let target = Point3::new(tx, ty, tz);
             let up = Vector3::new(ux, uy, uz);
             api.parameter_matrix("transform", Matrix4::look_at(&eye, &target, &up));
         }
     }

    for (k, v) in map {
        let Some(key) = k.as_str() else { continue; };
        if key == "name" || v.is_null() {
            continue;
        }

         // Don't pass through look-at inputs for camera: we either converted them into
         // a transform above, or the camera implementation doesn't consume them.
         if matches!(kind, ObjectKind::Camera) && matches!(key, "eye" | "target" | "up") {
             continue;
         }

        let mapped = map_param_key(key);
        let _ = apply_parameter(api, &mapped, v);
    }

    let ok = match kind {
        ObjectKind::Shader => api.shader(&name, object_type),
        ObjectKind::Modifier => api.modifier(&name, object_type),
        ObjectKind::Light => api.light(&name, object_type),
        ObjectKind::Camera => {
            let ok = api.camera(&name, object_type);
            if ok && api.options.get_optional_string("camera").is_none() {
                api.parameter_string("camera", &name);
                let _ = api.options("::options");
            }
            ok
        }
    };

    ok
}

fn apply_geometry(api: &mut ITraceAPI, geom_type: &str, values: Option<&Value>) -> bool {
    let Some(map) = values.and_then(|v| v.as_mapping()) else {
        UI::print_error(Module::API, format!("Geometry '{}' missing values", geom_type));
        return false;
    };

    let Some(name) = required_name(map, "geometry") else { return false; };

    let instance_val = map.get(&Value::String("instance".to_string()));

    for (k, v) in map {
        let Some(key) = k.as_str() else { continue; };
        if key == "name" || key == "instance" || v.is_null() {
            continue;
        }
        let mapped = map_param_key(key);
        let _ = apply_parameter(api, &mapped, v);
    }

    if !api.geometry(&name, geom_type) {
        return false;
    }

    if let Some(inst) = instance_val {
        return apply_instance(api, Some(inst), Some(&name));
    }
    true
}

fn apply_instance(api: &mut ITraceAPI, values: Option<&Value>, default_geometry: Option<&str>) -> bool {
    let Some(map) = values.and_then(|v| v.as_mapping()) else {
        UI::print_error(Module::API, "Instance missing values".to_string());
        return false;
    };

    let Some(name) = required_name(map, "instance") else { return false; };

    let geom = map
        .get(&Value::String("geometry".to_string()))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| default_geometry.map(|s| s.to_string()));

    let Some(geom) = geom else {
        UI::print_error(Module::GEOM, format!("Instance '{}' missing geometry", name));
        return false;
    };

    if let Some(shaders) = map.get(&Value::String("shaders".to_string())).and_then(|v| v.as_sequence()) {
        let names: Vec<String> = shaders.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
        if !names.is_empty() {
            api.parameter_string_array("shaders", names);
        }
    }

    if let Some(mods) = map.get(&Value::String("modifiers".to_string())).and_then(|v| v.as_sequence()) {
        let names: Vec<String> = mods.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
        if !names.is_empty() {
            api.parameter_string_array("modifiers", names);
        }
    }

    if let Some(t) = map.get(&Value::String("transform".to_string())) {
        if let Some(m) = parse_transform(t) {
            api.parameter_matrix("transform", m);
        }
    }

    api.instance(&name, &geom)
}

fn required_name(map: &Mapping, kind: &str) -> Option<String> {
    map.get(&Value::String("name".to_string()))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| {
            UI::print_error(Module::API, format!("{} missing required field 'name'", kind));
            None
        })
}

fn kind_name(k: ObjectKind) -> &'static str {
    match k {
        ObjectKind::Shader => "shader",
        ObjectKind::Modifier => "modifier",
        ObjectKind::Light => "light",
        ObjectKind::Camera => "camera",
    }
}

fn map_param_key(key: &str) -> String {
    match key {
        // Shader convenience
        "shininess" => "shiny".to_string(),
        "absorptionDistance" => "absorption.distance".to_string(),
        "absorptionColor" => "absorption.color".to_string(),

        // Camera convenience
        "shiftX" => "shift.x".to_string(),
        "shiftY" => "shift.y".to_string(),
        "shutterOpen" => "shutter.open".to_string(),
        "shutterClose" => "shutter.close".to_string(),

        // SunSky convenience
        "sunDirection" => "sundir".to_string(),
        "extendSky" => "ground.extendsky".to_string(),
        "groundColor" => "ground.color".to_string(),

        other => other.to_string(),
    }
}

fn apply_parameter(api: &mut ITraceAPI, key: &str, v: &Value) -> bool {
    if v.is_null() {
        return true;
    }

    // Interpolated array mappings: { interp: vertex|none|face|facevarying, data: [...] }
    // Also supports nested point arrays (e.g. [[x,y,z], ...]).
    if let Some(applied) = apply_typed_array_parameter(api, key, v) {
        return applied;
    }

    // color {r,g,b}
    if let Some(c) = parse_color(v) {
        api.parameter_list.add_color(key, c);
        return true;
    }

    // point/vector/texcoord
    if let Some(p) = parse_point_like(key, v) {
        match p {
            PointOrVector::Point(p) => api.parameter_point(key, p),
            PointOrVector::Vector(vv) => api.parameter_vector(key, vv),
            PointOrVector::Texcoord(tc) => api.parameter_texcoord(key, tc),
        }
        return true;
    }

    // matrix
    if let Some(m) = parse_matrix_mapping(v) {
        api.parameter_matrix(key, m);
        return true;
    }

    // arrays
    if let Some(seq) = v.as_sequence() {
        // Typed point/vector/texcoord arrays by key name.
        if let Some(applied) = apply_typed_array_sequence(api, key, seq) {
            return applied;
        }

        if seq.iter().all(|x| x.as_str().is_some()) {
            let data: Vec<String> = seq.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
            api.parameter_string_array(key, data);
            return true;
        }
        if seq.iter().all(|x| as_i32(x).is_some()) {
            let data: Vec<i32> = seq.iter().filter_map(as_i32).collect();
            api.parameter_int_array(key, data);
            return true;
        }
        if seq.iter().all(|x| as_f32(x).is_some()) {
            let data: Vec<f32> = seq.iter().filter_map(as_f32).collect();
            api.parameter_floats(key, InterpolationType::NONE, data);
            return true;
        }
        return false;
    }

    // scalars
    apply_scalar(api, key, v)
}

fn parse_interp(v: &Value) -> Option<InterpolationType> {
    let s = v.as_str()?.trim().to_ascii_lowercase();
    match s.as_str() {
        "none" => Some(InterpolationType::NONE),
        "vertex" => Some(InterpolationType::VERTEX),
        "face" => Some(InterpolationType::FACE),
        "facevarying" => Some(InterpolationType::FACEVARYING),
        _ => None,
    }
}

fn key_suggests_point_array(key: &str) -> bool {
    matches!(key.to_ascii_lowercase().as_str(), "points" | "particles")
}

fn key_suggests_vector_array(key: &str) -> bool {
    matches!(key.to_ascii_lowercase().as_str(), "normals")
}

fn key_suggests_texcoord_array(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k == "uvs" || k == "texcoords" || k.contains("uv")
}

fn flatten_f32_sequence(seq: &[Value]) -> Option<Vec<f32>> {
    let mut out: Vec<f32> = Vec::with_capacity(seq.len());
    for v in seq {
        out.push(as_f32(v)?);
    }
    Some(out)
}

fn flatten_vec2_sequence(seq: &[Value]) -> Option<Vec<f32>> {
    // Accept: [[x,y], ...]
    let mut out: Vec<f32> = Vec::new();
    for v in seq {
        let inner = v.as_sequence()?;
        if inner.len() != 2 {
            return None;
        }
        out.push(as_f32(&inner[0])?);
        out.push(as_f32(&inner[1])?);
    }
    Some(out)
}

fn flatten_vec3_sequence(seq: &[Value]) -> Option<Vec<f32>> {
    // Accept: [[x,y,z], ...]
    let mut out: Vec<f32> = Vec::new();
    for v in seq {
        let inner = v.as_sequence()?;
        if inner.len() != 3 {
            return None;
        }
        out.push(as_f32(&inner[0])?);
        out.push(as_f32(&inner[1])?);
        out.push(as_f32(&inner[2])?);
    }
    Some(out)
}

fn apply_typed_array_sequence(api: &mut ITraceAPI, key: &str, seq: &[Value]) -> Option<bool> {
    // Nested vectors/points/uvs
    if !seq.is_empty() && seq.iter().all(|v| v.as_sequence().is_some()) {
        if key_suggests_texcoord_array(key) {
            let data = flatten_vec2_sequence(seq)?;
            api.parameter_texcoords(key, InterpolationType::VERTEX, data);
            return Some(true);
        }
        if key_suggests_vector_array(key) {
            let data = flatten_vec3_sequence(seq)?;
            api.parameter_vectors(key, InterpolationType::VERTEX, data);
            return Some(true);
        }
        if key_suggests_point_array(key) {
            let data = flatten_vec3_sequence(seq)?;
            api.parameter_points(key, InterpolationType::VERTEX, data);
            return Some(true);
        }
        // Unknown nested arrays in .itr.
        return Some(false);
    }

    // Flat arrays that should be interpreted as points/vectors/uvs.
    if seq.iter().all(|x| as_f32(x).is_some()) {
        let data = flatten_f32_sequence(seq)?;
        if key_suggests_texcoord_array(key) {
            if data.len() % 2 != 0 {
                return Some(false);
            }
            api.parameter_texcoords(key, InterpolationType::VERTEX, data);
            return Some(true);
        }
        if key_suggests_vector_array(key) {
            if data.len() % 3 != 0 {
                return Some(false);
            }
            api.parameter_vectors(key, InterpolationType::VERTEX, data);
            return Some(true);
        }
        if key_suggests_point_array(key) {
            if data.len() % 3 != 0 {
                return Some(false);
            }
            api.parameter_points(key, InterpolationType::VERTEX, data);
            return Some(true);
        }
    }

    None
}

fn apply_typed_array_parameter(api: &mut ITraceAPI, key: &str, v: &Value) -> Option<bool> {
    let map = v.as_mapping()?;
    let data_v = map.get(&Value::String("data".to_string()))?;
    let interp = map
        .get(&Value::String("interp".to_string()))
        .and_then(parse_interp)
        .unwrap_or(InterpolationType::NONE);

    // Points/vectors/texcoords stored as nested arrays.
    if let Some(seq) = data_v.as_sequence() {
        if !seq.is_empty() && seq.iter().all(|v| v.as_sequence().is_some()) {
            if key_suggests_texcoord_array(key) {
                let data = flatten_vec2_sequence(seq)?;
                api.parameter_texcoords(key, interp, data);
                return Some(true);
            }
            if key_suggests_vector_array(key) {
                let data = flatten_vec3_sequence(seq)?;
                api.parameter_vectors(key, interp, data);
                return Some(true);
            }
            if key_suggests_point_array(key) {
                let data = flatten_vec3_sequence(seq)?;
                api.parameter_points(key, interp, data);
                return Some(true);
            }
            // Fall through to scalar array handling below.
        }
    }

    // Flat arrays.
    if let Some(seq) = data_v.as_sequence() {
        if seq.iter().all(|x| as_f32(x).is_some()) {
            let data = flatten_f32_sequence(seq)?;
            if key_suggests_texcoord_array(key) {
                if data.len() % 2 != 0 {
                    return Some(false);
                }
                api.parameter_texcoords(key, interp, data);
                return Some(true);
            }
            if key_suggests_vector_array(key) {
                if data.len() % 3 != 0 {
                    return Some(false);
                }
                api.parameter_vectors(key, interp, data);
                return Some(true);
            }
            if key_suggests_point_array(key) {
                if data.len() % 3 != 0 {
                    return Some(false);
                }
                api.parameter_points(key, interp, data);
                return Some(true);
            }
            // Generic float array with interpolation.
            api.parameter_floats(key, interp, data);
            return Some(true);
        }
        if seq.iter().all(|x| as_i32(x).is_some()) {
            // Interp for int arrays is currently ignored by the API.
            let data: Vec<i32> = seq.iter().filter_map(as_i32).collect();
            api.parameter_int_array(key, data);
            return Some(true);
        }
        if seq.iter().all(|x| x.as_str().is_some()) {
            let data: Vec<String> = seq.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
            api.parameter_string_array(key, data);
            return Some(true);
        }
        return Some(false);
    }

    Some(false)
}

fn apply_scalar(api: &mut ITraceAPI, key: &str, v: &Value) -> bool {
    if v.is_null() {
        return true;
    }
    if let Some(b) = v.as_bool() {
        api.parameter_bool(key, b);
        return true;
    }
    if let Some(i) = as_i32(v) {
        api.parameter_int(key, i);
        return true;
    }
    if let Some(f) = as_f32(v) {
        api.parameter_float(key, f);
        return true;
    }
    if let Some(s) = v.as_str() {
        api.parameter_string(key, s);
        return true;
    }
    false
}

fn parse_color(v: &Value) -> Option<Color> {
    let map = v.as_mapping()?;
    let r = map.get(&Value::String("r".to_string())).and_then(as_f32)?;
    let g = map.get(&Value::String("g".to_string())).and_then(as_f32)?;
    let b = map.get(&Value::String("b".to_string())).and_then(as_f32)?;
    Some(Color { r, g, b })
}

enum PointOrVector {
    Point(Point3),
    Vector(Vector3),
    Texcoord(Point2),
}

fn parse_point_like(param_name: &str, v: &Value) -> Option<PointOrVector> {
    // {x,y} => texcoord
    if let Some(m) = v.as_mapping() {
        let has_x = m.contains_key(&Value::String("x".to_string()));
        let has_y = m.contains_key(&Value::String("y".to_string()));
        let has_z = m.contains_key(&Value::String("z".to_string()));
        if has_x && has_y && !has_z {
            let x = m.get(&Value::String("x".to_string())).and_then(as_f32)?;
            let y = m.get(&Value::String("y".to_string())).and_then(as_f32)?;
            return Some(PointOrVector::Texcoord(Point2::new(x, y)));
        }
    }

    let (x, y, z) = parse_xyz(v)?;
    let lower = param_name.to_ascii_lowercase();
    let is_vec = matches!(lower.as_str(), "up" | "east" | "sundir" | "direction" | "normal") || lower.contains("dir");
    if is_vec {
        Some(PointOrVector::Vector(Vector3::new(x, y, z)))
    } else {
        Some(PointOrVector::Point(Point3::new(x, y, z)))
    }
}

fn parse_xyz(v: &Value) -> Option<(f32, f32, f32)> {
    if let Some(map) = v.as_mapping() {
        let x = map.get(&Value::String("x".to_string())).and_then(as_f32)?;
        let y = map.get(&Value::String("y".to_string())).and_then(as_f32)?;
        let z = map.get(&Value::String("z".to_string())).and_then(as_f32)?;
        return Some((x, y, z));
    }
    if let Some(seq) = v.as_sequence() {
        if seq.len() == 3 {
            return Some((as_f32(&seq[0])?, as_f32(&seq[1])?, as_f32(&seq[2])?));
        }
    }
    None
}

fn parse_matrix_mapping(v: &Value) -> Option<Matrix4> {
    let map = v.as_mapping()?;
    let keys = [
        "m00", "m01", "m02", "m03", "m10", "m11", "m12", "m13", "m20", "m21", "m22", "m23", "m30", "m31", "m32", "m33",
    ];
    let mut data = [0.0f32; 16];
    for (i, k) in keys.iter().enumerate() {
        let f = map.get(&Value::String((*k).to_string())).and_then(as_f32)?;
        data[i] = f;
    }
    Matrix4::from_array(data, true).ok()
}

fn parse_transform(v: &Value) -> Option<Matrix4> {
    // transform: [16]
    if let Some(seq) = v.as_sequence() {
        if seq.len() == 16 {
            let data: Vec<f32> = seq.iter().filter_map(as_f32).collect();
            if data.len() == 16 {
                return Matrix4::from_array(data.try_into().ok()?, true).ok();
            }
        }
        return None;
    }

    let map = v.as_mapping()?;

    // transform: { m00..m33 }
    // (This is the most direct representation and is used by some bundled examples.)
    if let Some(m) = parse_matrix_mapping(v) {
        return Some(m);
    }

    // transform: { transforms: [ {m00..}, ... ] }
    if let Some(ts) = map
        .get(&Value::String("transforms".to_string()))
        .and_then(|v| v.as_sequence())
    {
        let mut m = Matrix4::IDENTITY;
        for t in ts {
            if let Some(step) = parse_matrix_mapping(t) {
                m = step.multiply(&m);
            }
        }
        return Some(m);
    }

    // transform: { translate/scale/rotateX.. }
    let mut m = Matrix4::IDENTITY;
    for (k, val) in map {
        let Some(key) = k.as_str() else { continue; };
        let lower = key.to_ascii_lowercase();
        let step = match lower.as_str() {
            "translate" => {
                let (x, y, z) = parse_xyz(val)?;
                Matrix4::translation(x, y, z)
            }
            "scaleeq" | "scaleu" => Matrix4::scale_uniform(as_f32(val)?),
            "scale" => {
                if let Some(s) = as_f32(val) {
                    Matrix4::scale_uniform(s)
                } else if let Some(seq) = val.as_sequence() {
                    if seq.len() == 3 {
                        Matrix4::scale(as_f32(&seq[0])?, as_f32(&seq[1])?, as_f32(&seq[2])?)
                    } else {
                        Matrix4::IDENTITY
                    }
                } else {
                    Matrix4::IDENTITY
                }
            }
            "rotatex" => Matrix4::rotate_x(as_f32(val)?.to_radians()),
            "rotatey" => Matrix4::rotate_y(as_f32(val)?.to_radians()),
            "rotatez" => Matrix4::rotate_z(as_f32(val)?.to_radians()),
            _ => continue,
        };
        m = step.multiply(&m);
    }
    Some(m)
}

fn as_f32(v: &Value) -> Option<f32> {
    match v {
        Value::Number(n) => n.as_f64().map(|f| f as f32),
        Value::String(s) => s.parse::<f32>().ok(),
        _ => None,
    }
}

fn as_i32(v: &Value) -> Option<i32> {
    match v {
        Value::Number(n) => n.as_i64().and_then(|i| i32::try_from(i).ok()),
        Value::String(s) => s.parse::<i32>().ok(),
        _ => None,
    }
}
