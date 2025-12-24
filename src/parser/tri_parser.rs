use std::fs::File;
use std::io::Write;

use crate::core::{InterpolationType, SceneParser};
use crate::itrace_api::ITraceAPI;
use crate::system::{Module, Parser, UI};

#[derive(Clone, Debug, Default)]
pub struct TriParser;

impl TriParser {
    pub fn parse_file(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        UI::print_info(Module::USER, format!("TRI - Reading geometry: \"{}\" ...", filename));

        let mut parser = match Parser::new(filename) {
            Ok(p) => p,
            Err(err) => {
                UI::print_error(Module::USER, format!("TRI - Unable to open {}: {}", filename, err));
                return false;
            }
        };

        let num_verts = match parser.get_next_int() {
            Ok(v) => v.max(0) as usize,
            Err(err) => {
                UI::print_error(Module::USER, format!("TRI - Failed to read vertex count: {}", err));
                return false;
            }
        };

        let mut verts = Vec::with_capacity(3 * num_verts);
        for _ in 0..num_verts {
            let x = match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("TRI - Vertex read error: {}", e)); return false; } };
            let y = match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("TRI - Vertex read error: {}", e)); return false; } };
            let z = match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("TRI - Vertex read error: {}", e)); return false; } };
            verts.extend_from_slice(&[x, y, z]);
            // Skip normal/uv tokens
            if let Err(err) = parser.get_next_token() {
                UI::print_warning(Module::USER, format!("TRI - Missing vertex attribute token: {}", err));
            }
            if let Err(err) = parser.get_next_token() {
                UI::print_warning(Module::USER, format!("TRI - Missing vertex attribute token: {}", err));
            }
        }

        let num_tris = match parser.get_next_int() {
            Ok(v) => v.max(0) as usize,
            Err(err) => {
                UI::print_error(Module::USER, format!("TRI - Failed to read triangle count: {}", err));
                return false;
            }
        };

        let mut triangles = Vec::with_capacity(3 * num_tris);
        for _ in 0..num_tris {
            let a = match parser.get_next_int() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("TRI - Triangle read error: {}", e)); return false; } };
            let b = match parser.get_next_int() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("TRI - Triangle read error: {}", e)); return false; } };
            let c = match parser.get_next_int() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("TRI - Triangle read error: {}", e)); return false; } };
            triangles.extend_from_slice(&[a, b, c]);
        }

        api.clear_parameters(false);
        api.parameter_int_array("triangles", triangles.clone());
        api.parameter_points("points", InterpolationType::VERTEX, verts.clone());
        let geom_created = api.create_geometry(filename, "triangle_mesh");
        api.clear_parameters(true);
        if !geom_created {
            UI::print_error(Module::USER, format!("TRI - Failed to create geometry for {}", filename));
            return false;
        }

        let shader_name = format!("{}.shader", filename);
        api.clear_parameters(false);
        let shader_created = api.create_shader(&shader_name, "simple");
        api.clear_parameters(true);
        if !shader_created {
            UI::print_error(Module::USER, format!("TRI - Failed to create shader {}", shader_name));
            return false;
        }

        api.clear_parameters(false);
        api.parameter_string("geometry", filename);
        api.parameter_string_array("shaders", vec![shader_name.clone()]);
        let instance_created = api.create_instance(&format!("{}.instance", filename));
        api.clear_parameters(true);
        if !instance_created {
            UI::print_error(Module::USER, format!("TRI - Failed to create instance for {}", filename));
            return false;
        }

        // Emit RA3 companion file
        let ra3_name = filename.replace(".tri", ".ra3");
        if let Err(err) = Self::write_ra3(&ra3_name, verts, triangles) {
            UI::print_warning(Module::USER, format!("TRI - Failed to write {}: {}", ra3_name, err));
        }

        true
    }

    fn write_ra3(path: &str, verts: Vec<f32>, triangles: Vec<i32>) -> std::io::Result<()> {
        let mut file = File::create(path)?;
        file.write_all(&(verts.len() as i32 / 3).to_le_bytes())?;
        file.write_all(&(triangles.len() as i32 / 3).to_le_bytes())?;
        for v in verts.iter() {
            file.write_all(&v.to_le_bytes())?;
        }
        for t in triangles.iter() {
            file.write_all(&t.to_le_bytes())?;
        }
        Ok(())
    }
}

impl SceneParser for TriParser {
    fn parse(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        self.parse_file(filename, api)
    }
}
