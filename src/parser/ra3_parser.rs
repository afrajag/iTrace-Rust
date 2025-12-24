use std::fs;

use crate::core::{InterpolationType, SceneParser};
use crate::itrace_api::ITraceAPI;
use crate::system::{Module, UI};

#[derive(Clone, Debug, Default)]
pub struct Ra3Parser;

impl Ra3Parser {
    pub fn parse_file(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        UI::print_info(Module::USER, format!("RA3 - Reading geometry: \"{}\" ...", filename));

        let bytes = match fs::read(filename) {
            Ok(b) => b,
            Err(err) => {
                UI::print_error(Module::USER, format!("RA3 - Failed to read {}: {}", filename, err));
                return false;
            }
        };

        if bytes.len() < 8 {
            UI::print_error(Module::USER, "RA3 - File too small to contain header".to_string());
            return false;
        }

        let mut offset = 0;
        let next_i32 = |data: &[u8], off: &mut usize| -> Option<i32> {
            if *off + 4 > data.len() {
                return None;
            }
            let v = i32::from_le_bytes([data[*off], data[*off + 1], data[*off + 2], data[*off + 3]]);
            *off += 4;
            Some(v)
        };

        let num_verts = match next_i32(&bytes, &mut offset) {
            Some(v) if v >= 0 => v as usize,
            _ => {
                UI::print_error(Module::USER, "RA3 - Invalid vertex count".to_string());
                return false;
            }
        };
        let num_tris = match next_i32(&bytes, &mut offset) {
            Some(v) if v >= 0 => v as usize,
            _ => {
                UI::print_error(Module::USER, "RA3 - Invalid triangle count".to_string());
                return false;
            }
        };

        let verts_floats = 3 * num_verts;
        let mut verts = Vec::with_capacity(verts_floats);
        for _ in 0..verts_floats {
            if offset + 4 > bytes.len() {
                UI::print_error(Module::USER, "RA3 - Unexpected EOF while reading vertices".to_string());
                return false;
            }
            verts.push(f32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]));
            offset += 4;
        }

        let tris_ints = 3 * num_tris;
        let mut tris = Vec::with_capacity(tris_ints);
        for _ in 0..tris_ints {
            if offset + 4 > bytes.len() {
                UI::print_error(Module::USER, "RA3 - Unexpected EOF while reading triangles".to_string());
                return false;
            }
            tris.push(i32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ]));
            offset += 4;
        }

        api.clear_parameters(false);
        api.parameter_int_array("triangles", tris);
        api.parameter_points("points", InterpolationType::VERTEX, verts);
        let geom_created = api.create_geometry(filename, "triangle_mesh");
        api.clear_parameters(true);

        if !geom_created {
            UI::print_error(Module::USER, format!("RA3 - Failed to create geometry for {}", filename));
            return false;
        }

        let shader_name = "ra3shader";
        api.clear_parameters(false);
        let shader_created = api.create_shader(shader_name, "simple");
        api.clear_parameters(true);
        if !shader_created {
            UI::print_error(Module::USER, "RA3 - Failed to create default shader".to_string());
            return false;
        }

        api.clear_parameters(false);
        api.parameter_string("geometry", filename);
        api.parameter_string_array("shaders", vec![shader_name.to_string()]);
        let instance_created = api.create_instance(&format!("{}.instance", filename));
        api.clear_parameters(true);

        if !instance_created {
            UI::print_error(Module::USER, format!("RA3 - Failed to create instance for {}", filename));
            return false;
        }

        true
    }
}

impl SceneParser for Ra3Parser {
    fn parse(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        self.parse_file(filename, api)
    }
}
