use std::fs;

use crate::core::{InterpolationType, SceneParser};
use crate::itrace_api::ITraceAPI;
use crate::math::{Matrix4, Point3, Vector3};
use crate::system::{Module, Parser, UI};

#[derive(Clone, Debug, Default)]
pub struct Ra2Parser;

impl Ra2Parser {
    pub fn parse_file(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        if !self.read_geometry(filename, api) {
            return false;
        }
        self.read_camera(filename, api)
    }

    fn read_geometry(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        UI::print_info(Module::USER, format!("RA2 - Reading geometry: \"{}\" ...", filename));

        let bytes = match fs::read(filename) {
            Ok(b) => b,
            Err(err) => {
                UI::print_error(Module::USER, format!("RA2 - Failed to read {}: {}", filename, err));
                return false;
            }
        };

        if bytes.len() % 4 != 0 {
            UI::print_warning(Module::USER, format!("RA2 - Byte length {} is not a multiple of 4; data may be corrupted", bytes.len()));
        }

        let mut data: Vec<f32> = Vec::with_capacity(bytes.len() / 4);
        for chunk in bytes.chunks_exact(4) {
            data.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        if data.len() % 9 != 0 {
            UI::print_warning(Module::USER, format!("RA2 - Float count {} is not a multiple of 9", data.len()));
        }

        let mut triangles = Vec::with_capacity(3 * (data.len() / 9));
        for i in 0..triangles.capacity() {
            triangles.push(i as i32);
        }

        api.clear_parameters(false);
        api.parameter_points("points", InterpolationType::VERTEX, data);
        api.parameter_int_array("triangles", triangles);
        let geom_created = api.create_geometry(filename, "triangle_mesh");
        api.clear_parameters(true);

        if !geom_created {
            UI::print_error(Module::USER, format!("RA2 - Failed to create geometry for {}", filename));
            return false;
        }

        let shader_name = format!("{}.shader", filename);
        api.clear_parameters(false);
        let shader_created = api.create_shader(&shader_name, "simple");
        api.clear_parameters(true);

        if !shader_created {
            UI::print_error(Module::USER, format!("RA2 - Failed to create shader {}", shader_name));
            return false;
        }

        api.clear_parameters(false);
        api.parameter_string("geometry", filename);
        api.parameter_string_array("shaders", vec![shader_name.clone()]);
        let instance_created = api.create_instance(&format!("{}.instance", filename));
        api.clear_parameters(true);

        if !instance_created {
            UI::print_error(Module::USER, format!("RA2 - Failed to create instance for {}", filename));
            return false;
        }

        true
    }

    fn read_camera(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        let cam_file = filename.replace(".ra2", ".txt");
        UI::print_info(Module::USER, format!("RA2 - Reading camera  : \"{}\" ...", cam_file));

        let mut parser = match Parser::new(&cam_file) {
            Ok(p) => p,
            Err(err) => {
                UI::print_warning(Module::USER, format!("RA2 - Camera file not found ({}): {}", cam_file, err));
                return true; // geometry already loaded
            }
        };

        let eye = Point3 {
            x: match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("RA2 - Camera parse error: {}", e)); return false; } },
            y: match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("RA2 - Camera parse error: {}", e)); return false; } },
            z: match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("RA2 - Camera parse error: {}", e)); return false; } },
        };
        let target = Point3 {
            x: match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("RA2 - Camera parse error: {}", e)); return false; } },
            y: match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("RA2 - Camera parse error: {}", e)); return false; } },
            z: match parser.get_next_float() { Ok(v) => v, Err(e) => { UI::print_error(Module::USER, format!("RA2 - Camera parse error: {}", e)); return false; } },
        };

        let up = match parser.get_next_int() {
            Ok(0) => Vector3::new(1.0, 0.0, 0.0),
            Ok(1) => Vector3::new(0.0, 1.0, 0.0),
            Ok(2) => Vector3::new(0.0, 0.0, 1.0),
            Ok(_) => {
                UI::print_warning(Module::USER, "RA2 - Invalid up vector specification - using Z axis".to_string());
                Vector3::new(0.0, 0.0, 1.0)
            }
            Err(err) => {
                UI::print_error(Module::USER, format!("RA2 - Camera parse error: {}", err));
                return false;
            }
        };

        let transform = Matrix4::look_at(&eye, &target, &up);
        let camera_name = format!("{}.camera", cam_file);

        api.clear_parameters(false);
        api.parameter_matrix("transform", transform);
        api.parameter_float("fov", 80.0);
        let cam_created = api.create_camera(&camera_name, "pinhole");
        api.clear_parameters(true);

        if !cam_created {
            UI::print_error(Module::USER, format!("RA2 - Failed to create camera {}", camera_name));
            return false;
        }

        api.clear_parameters(false);
        api.parameter_string("camera", &camera_name);
        api.parameter_int("resolutionX", 1024);
        api.parameter_int("resolutionY", 1024);
        api.apply_options();
        api.clear_parameters(true);

        true
    }
}

impl SceneParser for Ra2Parser {
    fn parse(&self, filename: &str, api: &mut ITraceAPI) -> bool {
        self.parse_file(filename, api)
    }
}
