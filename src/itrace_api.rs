use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::core::{BufferDisplay, Camera, Display, FileDisplay, Geometry, ImageSampler, Instance, InterpolationType, LightSource, Modifier, NullSampler, RenderObject, Scene, Shader};
use crate::core::shader::NormalShader;
use crate::plugin_registry::PluginRegistry;
use crate::system::{Module, UI};
use crate::image::ColorFactory;
use crate::image::{Bitmap, BitmapError};
use crate::math::{Matrix4, Point2, Point3, Vector3};
use crate::render_object_map::RenderObjectMap;
use crate::core::options::Options;
use crate::core::parameter_list::ParameterList;
use crate::system::SearchPath;

pub struct ITraceAPI {
    pub options: Options,
    pub parameter_list: ParameterList,
    pub scene: Scene,
    pub render_objects: RenderObjectMap,
    geometries: HashMap<String, Arc<Geometry>>,
    shaders: HashMap<String, Arc<dyn Shader>>,
    modifiers: HashMap<String, Arc<dyn Modifier>>,
    lights: HashMap<String, Arc<dyn LightSource>>,
    cameras: HashMap<String, Arc<Camera>>,
    instances: HashMap<String, Arc<Instance>>,
    geometry_default_shaders: HashMap<String, Vec<String>>,
    include_path: SearchPath,
    texture_path: SearchPath,
    current_frame: i32,
    current_object_name: Option<String>,
}

impl Default for ITraceAPI {
    fn default() -> Self {
        Self::new()
    }
}

impl ITraceAPI {
    pub fn new() -> Self {
        let mut api = Self {
            options: Options::new(),
            parameter_list: ParameterList::new(),
            scene: Scene::new(),
            render_objects: RenderObjectMap::new(),
            geometries: HashMap::new(),
            shaders: HashMap::new(),
            modifiers: HashMap::new(),
            lights: HashMap::new(),
            cameras: HashMap::new(),
            instances: HashMap::new(),
            geometry_default_shaders: HashMap::new(),
            include_path: SearchPath::new("include"),
            texture_path: SearchPath::new("texture"),
            current_frame: 1,
            current_object_name: None,
        };

        // Match Java's ImageParameter defaults so scenes which don't explicitly set
        // these parameters render with the same baseline quality.
        // Reference: Java ImageParameter.java
        api.options.list.add_integer("resolutionX", 1920);
        api.options.list.add_integer("resolutionY", 1080);
        api.options.list.add_integer("aa.min", 0);
        api.options.list.add_integer("aa.max", 2);
        // Match Java's ImageParameter default (4). This affects both quality and
        // ray statistics for scenes which don't explicitly specify `aa.samples`.
        api.options.list.add_integer("aa.samples", 4);
        api.options.list.add_boolean("aa.jitter", false);
        api.options.list.add_boolean("aa.cache", false);

        api
    }

    /// Name of the object currently being updated (set by create_* helpers).
    pub fn current_object_name(&self) -> Option<&str> {
        self.current_object_name.as_deref()
    }

    /// Register a default shader name list for instances of a given geometry.
    pub fn register_geometry_default_shaders(&mut self, geometry_name: &str, shader_names: Vec<String>) {
        self.geometry_default_shaders.insert(geometry_name.to_string(), shader_names);
    }

    /// Look up default shader name list for instances of a given geometry.
    pub fn lookup_geometry_default_shaders(&self, geometry_name: &str) -> Option<&[String]> {
        self.geometry_default_shaders.get(geometry_name).map(|v| v.as_slice())
    }

    /// Reset all state to defaults, clearing objects, parameters, and search paths.
    pub fn reset(&mut self) {
        *self = ITraceAPI::new();
    }

    /// Clear parameter list, optionally warning on unused entries.
    pub fn clear_parameters(&mut self, show_unused: bool) {
        self.parameter_list.clear(show_unused);
    }

    // ---------------------------------------------------------------------
    // Parameter helpers
    // ---------------------------------------------------------------------
    pub fn parameter_string(&mut self, name: &str, value: &str) {
        self.parameter_list.add_string(name, value);
    }

    pub fn parameter_bool(&mut self, name: &str, value: bool) {
        self.parameter_list.add_boolean(name, value);
    }

    pub fn parameter_int(&mut self, name: &str, value: i32) {
        self.parameter_list.add_integer(name, value);
    }

    pub fn parameter_float(&mut self, name: &str, value: f32) {
        self.parameter_list.add_float(name, value);
    }

    pub fn parameter_point(&mut self, name: &str, value: Point3) {
        self.parameter_list.add_points(name, InterpolationType::NONE, vec![value.x, value.y, value.z]);
    }

    pub fn parameter_vector(&mut self, name: &str, value: Vector3) {
        self.parameter_list.add_vectors(name, InterpolationType::NONE, vec![value.x, value.y, value.z]);
    }

    pub fn parameter_texcoord(&mut self, name: &str, value: Point2) {
        self.parameter_list.add_texcoords(name, InterpolationType::NONE, vec![value.x, value.y]);
    }

    pub fn parameter_matrix(&mut self, name: &str, value: Matrix4) {
        self.parameter_list.add_matrices(name, InterpolationType::NONE, value.as_row_major().to_vec());
    }

    pub fn parameter_floats(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        self.parameter_list.add_floats(name, interp, data);
    }

    pub fn parameter_points(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        self.parameter_list.add_points(name, interp, data);
    }

    pub fn parameter_vectors(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        self.parameter_list.add_vectors(name, interp, data);
    }

    pub fn parameter_texcoords(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        self.parameter_list.add_texcoords(name, interp, data);
    }

    pub fn parameter_matrices(&mut self, name: &str, interp: InterpolationType, data: Vec<f32>) {
        self.parameter_list.add_matrices(name, interp, data);
    }

    /// Resolve a texture path using the configured search paths.
    pub fn resolve_texture_path(&self, filename: &str) -> String {
        self.texture_path.resolve_path(filename)
    }

    /// Resolve an include path (public for scene-includes and shaders).
    pub fn resolve_include_path(&self, base_dir: Option<&Path>, name: &str) -> PathBuf {
        if Path::new(name).is_absolute() {
            return PathBuf::from(name);
        }
        if let Some(dir) = base_dir {
            let candidate = dir.join(name);
            if candidate.exists() {
                return candidate;
            }
        }
        PathBuf::from(self.include_path.resolve_path(name))
    }

    /// Include and parse another scene file, mirroring Java's include handling.
    pub fn include(&mut self, filename: &str) -> bool {
        self.include_with_base(None, filename)
    }

    /// Include helper that allows specifying a base directory for relative resolution.
    pub fn include_with_base(&mut self, base_dir: Option<&Path>, filename: &str) -> bool {
        if filename.is_empty() {
            return false;
        }

        // Match Java log ordering: resolve then parse.
        let display_name = if let Some(stripped) = filename.strip_prefix("//") { stripped } else { filename };
        UI::print_detailed(Module::SYS, format!("Resolving include path \"{}\" ...", display_name));

        let resolved = self.resolve_include_path(base_dir, filename);
        let ext = resolved
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_else(|| "".to_string());

        let parser = {
            let plugins = PluginRegistry::parser_plugins().lock().unwrap();
            plugins.create_object(&ext)
        };

        let Some(p) = parser else {
            UI::print_error(Module::API, format!("Unable to find a suitable parser for: \"{}\" (extension: {})", resolved.display(), ext));
            return false;
        };

        if let Some(parent) = resolved.parent().and_then(|p| p.to_str()) {
            self.include_path.add_search_path(parent);
            self.texture_path.add_search_path(parent);
        }

        let path_str = resolved.to_string_lossy();

        // Java prints the *requested* include name in the parsing log.
        let mut timer = crate::system::Timer::default();
        timer.start();
        UI::print_info(Module::API, format!("Parsing \"{}\" ...", display_name));

        let ok = p.parse(&path_str, self);
        if ok {
            timer.end();
            UI::print_info(Module::API, "Done parsing.".to_string());
            UI::print_info(Module::API, format!("Parsing time: {}ms", timer.elapsed().as_millis()));
        }
        ok
    }

    /// Remove a render object (geometry, instance, light, etc.) by name.
    pub fn remove(&mut self, name: &str) {
        self.render_objects.remove(name);
        self.geometries.remove(name);
        self.shaders.remove(name);
        self.modifiers.remove(name);
        self.lights.remove(name);
        self.cameras.remove(name);
        self.instances.remove(name);
    }

    /// Declare or update a shader using the current parameter list.
    pub fn shader(&mut self, name: &str, shader_type: &str) -> bool {
        let ok = self.create_shader(name, shader_type);
        self.clear_parameters(true);
        ok
    }

    /// Declare or update a modifier using the current parameter list.
    pub fn modifier(&mut self, name: &str, modifier_type: &str) -> bool {
        let ok = self.create_modifier(name, modifier_type);
        self.clear_parameters(true);
        ok
    }

    /// Declare or update a geometry using the current parameter list.
    pub fn geometry(&mut self, name: &str, geometry_type: &str) -> bool {
        let ok = self.create_geometry(name, geometry_type);
        self.clear_parameters(true);
        ok
    }

    /// Declare or update an instance pointing to a geometry name.
    pub fn instance(&mut self, name: &str, geoname: &str) -> bool {
        self.parameter_string("geometry", geoname);
        let ok = self.create_instance(name);
        self.clear_parameters(true);
        ok
    }

    /// Declare or update a light source.
    pub fn light(&mut self, name: &str, light_type: &str) -> bool {
        let ok = self.create_light(name, light_type);
        self.clear_parameters(true);
        ok
    }

    /// Declare or update a camera.
    pub fn camera(&mut self, name: &str, lens_type: &str) -> bool {
        let ok = self.create_camera(name, lens_type);
        self.clear_parameters(true);
        ok
    }

    /// Update options from the current parameter list. The name is currently informational.
    pub fn options(&mut self, _name: &str) -> bool {
        let ok = self.apply_options();
        self.clear_parameters(true);
        ok
    }

    /// Plugin declarations are unsupported; log and return.
    pub fn plugin(&mut self, plugin_type: &str, name: &str, _code: &str) {
        UI::print_warning(Module::API, format!("Plugin declaration for type '{}' name '{}' is not supported in this build", plugin_type, name));
    }

    /// Set the current frame value (kept for parity).
    pub fn current_frame(&mut self, frame: i32) {
        self.current_frame = frame;
    }

    pub fn parameter_string_array(&mut self, name: &str, data: Vec<String>) {
        self.parameter_list.add_string_array(name, data);
    }

    pub fn parameter_int_array(&mut self, name: &str, data: Vec<i32>) {
        self.parameter_list.add_integer_array(name, data);
    }

    /// Register a search path hint (placeholder: no-op beyond logging for now).
    pub fn searchpath(&mut self, kind: &str, path: &str) {
        match kind {
            "include" => self.include_path.add_search_path(path),
            "texture" => self.texture_path.add_search_path(path),
            other => UI::print_warning(Module::SYS, format!("Unknown searchpath kind '{}'", other)),
        }
    }

    /// Load a bitmap using the registered bitmap readers, resolving through the texture search path.
    pub fn load_bitmap(&self, filename: &str, is_linear: bool) -> Result<Bitmap, BitmapError> {
        let resolved = self.resolve_texture_path(filename);
        let ext = Path::new(&resolved)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();

        let plugins = PluginRegistry::bitmap_reader_plugins().lock().unwrap();
        let reader = plugins
            .get(&ext)
            .or_else(|| plugins.get(filename))
            .or_else(|| plugins.get(&resolved));

        if let Some(r) = reader {
            return r.load(&resolved, is_linear);
        }

        PluginRegistry::warn_unknown("bitmap reader", &ext);
        Err(BitmapError::Unsupported(format!("No bitmap reader for extension '{}'", ext)))
    }

    /// Save a bitmap using the registered bitmap writers, inferring writer from extension.
    pub fn save_bitmap(&self, filename: &str, bitmap: &Bitmap) -> Result<(), BitmapError> {
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        let plugins = PluginRegistry::bitmap_writer_plugins().lock().unwrap();
        if let Some(w) = plugins.get(&ext) {
            return w.save(filename, bitmap);
        }
        PluginRegistry::warn_unknown("bitmap writer", &ext);
        Err(BitmapError::Unsupported(format!("No bitmap writer for extension '{}'", ext)))
    }

    // ---------------------------------------------------------------------
    // Object registration helpers (geometry/shader/light/instance) mirrored from RenderObjectMap
    // ---------------------------------------------------------------------
    pub fn add_shader(&mut self, name: &str, shader: std::sync::Arc<dyn Shader>) {
        self.render_objects.put_shader(name, shader);
    }

    pub fn add_modifier(&mut self, name: &str, modifier: std::sync::Arc<dyn Modifier>) {
        self.render_objects.put_modifier(name, modifier);
    }

    pub fn add_geometry(&mut self, name: &str, geometry: std::sync::Arc<Geometry>) {
        self.render_objects.put_geometry(name, geometry);
    }

    pub fn add_instance(&mut self, name: &str, instance: std::sync::Arc<Instance>) {
        self.render_objects.put_instance(name, instance);
    }

    pub fn add_light(&mut self, name: &str, light: std::sync::Arc<dyn LightSource>) {
        self.render_objects.put_light(name, light);
    }

    pub fn add_camera(&mut self, name: &str, camera: std::sync::Arc<Camera>) {
        self.render_objects.put_camera(name, camera);
    }

    pub fn generate_unique_name(&self, prefix: &str) -> String {
        self.render_objects.generate_unique_name(prefix)
    }

    pub fn warn_unknown_plugin(&self, category: &str, name: &str) {
        UI::print_warning(Module::API, format!("Unknown {} type '{}'", category, name));
    }

    fn with_parameters<T>(&mut self, f: impl FnOnce(&mut ParameterList, &mut ITraceAPI) -> T) -> T {
        let mut params = std::mem::replace(&mut self.parameter_list, ParameterList::new());
        let result = f(&mut params, self);
        self.parameter_list = params;
        result
    }

    pub fn apply_options(&mut self) -> bool {
        self.with_parameters(|pl, api| {
            UI::print_detailed(Module::API, "Updating options object \"::options\"".to_string());
            // Java's Options are persistent and updated/overridden by successive parameter
            // applications. We must *merge* into existing options, not replace them.
            let mut options = api.options.clone();
            let result = options.update(pl, api);
            // Options absorb the entire parameter list; mark them as consumed to avoid unused warnings on clear.
            pl.mark_all_checked();
            api.options = options;
            result
        })
    }

    fn select_plugin_name(&mut self, param: &str, default: &'static str) -> String {
        self.options.get_string_or_default(param, default)
    }

    fn ensure_scene_camera(&mut self) {
        if self.scene.camera().is_some() {
            return;
        }
        if let Some(cam_name) = self.options.get_optional_string("camera") {
            if let Some(cam) = self.render_objects.lookup_camera(&cam_name) {
                self.scene.set_camera(Some(cam));
                return;
            }
            UI::print_warning(Module::CAM, format!("Camera '{}' not found", cam_name));
        }
        if let Some((_, cam)) = self.cameras.iter().next() {
            self.scene.set_camera(Some(cam.clone()));
        }
    }

    /// Render the scene using the selected sampler.
    ///
    /// This performs a small preflight (resolution clamp + scene stats) before creating the display.
    pub fn render(&mut self, output_filename: Option<&str>) -> bool {
        let output_path_owned = output_filename
            .map(|s| s.to_string())
            .or_else(|| self.options.get_optional_string("output"));
        let output_path = output_path_owned.as_deref();

        // We need the resolution preflight before choosing the default display.
        self.rebuild_scene_lists();
        self.ensure_scene_camera();
        self.scene.preflight(&mut self.options);
        let (w, h) = self.scene.resolution();

        let exposure_stops = self.options.get_float("exposure", 0.0);
        let mut display = self.make_display(w as usize, h as usize, output_path, exposure_stops);
        self.render_after_preflight(display.as_mut())
    }

    /// Same as `render`, but renders into a caller-provided display.
    ///
    /// This is required for GUI displays on platforms where the window event loop must run
    /// on the main thread (e.g. macOS).
    pub fn render_with_display(&mut self, display: &mut dyn Display) -> bool {
        self.rebuild_scene_lists();
        self.ensure_scene_camera();

        // Match render(): preflight resolution + scene info exactly once.
        self.scene.preflight(&mut self.options);

        self.render_after_preflight(display)
    }

    fn render_after_preflight(&mut self, display: &mut dyn Display) -> bool {

        // Shader override (debug):
        // - Highest priority: env var for normals visualization
        // - Otherwise: options-driven override.shader / override.photons (parsed from scene)
        if std::env::var("ITRACE_DEBUG_NORMALS")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
        {
            let shader: Arc<dyn Shader> = Arc::new(NormalShader::default());
            self.scene.set_shader_override(Some(shader), false);
            UI::print_info(Module::LIGHT, "Shader override: normals (ITRACE_DEBUG_NORMALS)".to_string());
        } else {
            let photon_override = self.options.get_bool("override.photons", false);
            if let Some(shader_name) = self.options.get_optional_string("override.shader") {
                if let Some(shader) = self.render_objects.lookup_shader(&shader_name) {
                    self.scene.set_shader_override(Some(shader), photon_override);
                    UI::print_info(
                        Module::LIGHT,
                        format!("Shader override: '{}' (photons={})", shader_name, photon_override),
                    );
                } else {
                    UI::print_warning(Module::LIGHT, format!("Override shader '{}' not found", shader_name));
                    self.scene.set_shader_override(None, false);
                }
            } else {
                self.scene.set_shader_override(None, false);
            }
        }

        let filter_name = self.select_plugin_name("filter", PluginRegistry::default_filter());
        let accel_name = self.select_plugin_name("accel", PluginRegistry::default_accel());
        let sampler_name = self.select_plugin_name("sampler", PluginRegistry::default_image_sampler());

        // Validate filter presence; fall back to default if missing.
        let filter_name = {
            let plugins = PluginRegistry::filter_plugins().lock().unwrap();
            if plugins.create_object(&filter_name).is_some() {
                filter_name
            } else {
                PluginRegistry::warn_unknown("filter", &filter_name);
                PluginRegistry::default_filter().to_string()
            }
        };

        // Validate sampler presence; fall back to null sampler if missing.
        let mut sampler: Box<dyn ImageSampler> = {
            let plugins = PluginRegistry::image_sampler_plugins().lock().unwrap();
            if let Some(s) = plugins.create_object(&sampler_name) {
                s
            } else {
                PluginRegistry::warn_unknown("image sampler", &sampler_name);
                Box::new(NullSampler)
            }
        };

        let mut accel_name_final = accel_name.clone();
        {
            let plugins = PluginRegistry::accel_plugins().lock().unwrap();
            if plugins.create_object(&accel_name).is_none() {
                PluginRegistry::warn_unknown("accel", &accel_name);
                accel_name_final = PluginRegistry::default_accel().to_string();
            }
        }

        if !self.scene.render(&mut self.options, sampler.as_mut(), display) {
            UI::print_error(Module::IMG, format!("Render failed (sampler='{}')", sampler_name));
            return false;
        }

        if !UI::java_log_style() {
            UI::print_info(
                Module::API,
                format!(
                    "Render complete (accel_option='{}', scene_accel='{}', filter='{}', sampler='{}')",
                    accel_name_final,
                    self.scene.accel_type_name(),
                    filter_name,
                    sampler_name
                ),
            );
        }
        true
    }

    pub fn create_shader(&mut self, name: &str, shader_type: &str) -> bool {
        let plugins = PluginRegistry::shader_plugins().lock().unwrap();
        if let Some(mut shader) = plugins.create_object(shader_type) {
            UI::print_detailed(Module::API, format!("Updating shader object \"{}\"", name));
            let updated = self.with_parameters(|pl, api| shader.update(pl, api));
            if updated {
                let shader_arc: Arc<dyn Shader> = Arc::from(shader);
                self.register_shader(name.to_string(), shader_arc.clone());
                self.add_shader(name, shader_arc);
                return true;
            }
            UI::print_error(Module::API, format!("Shader '{}' update failed", name));
            return false;
        }
        self.warn_unknown_plugin("shader", shader_type);
        false
    }

    pub fn create_modifier(&mut self, name: &str, modifier_type: &str) -> bool {
        let plugins = PluginRegistry::modifier_plugins().lock().unwrap();
        if let Some(mut modifier) = plugins.create_object(modifier_type) {
            UI::print_detailed(Module::API, format!("Updating modifier object \"{}\"", name));
            let updated = self.with_parameters(|pl, api| modifier.update(pl, api));
            if updated {
                let modifier_arc: Arc<dyn Modifier> = Arc::from(modifier);
                self.register_modifier(name.to_string(), modifier_arc.clone());
                self.add_modifier(name, modifier_arc);
                return true;
            }
            UI::print_error(Module::API, format!("Modifier '{}' update failed", name));
            return false;
        }
        self.warn_unknown_plugin("modifier", modifier_type);
        false
    }

    pub fn create_light(&mut self, name: &str, light_type: &str) -> bool {
        let plugins = PluginRegistry::light_source_plugins().lock().unwrap();
        if let Some(mut light) = plugins.create_object(light_type) {
            UI::print_detailed(Module::API, format!("Updating light object \"{}\"", name));
            let updated = self.with_parameters(|pl, api| light.update(pl, api));
            if updated {
                let light_arc: Arc<dyn LightSource> = Arc::from(light);
                self.register_light(name.to_string(), light_arc.clone());
                self.add_light(name, light_arc);
                return true;
            }
            UI::print_error(Module::API, format!("Light '{}' update failed", name));
            return false;
        }
        self.warn_unknown_plugin("light", light_type);
        false
    }

    pub fn create_geometry(&mut self, name: &str, geometry_type: &str) -> bool {
        {
            let tess_plugins = PluginRegistry::tesselatable_plugins().lock().unwrap();
            if let Some(mut tess) = tess_plugins.create_object(geometry_type) {
                UI::print_detailed(Module::API, format!("Updating geometry object \"{}\"", name));
                let prev = self.current_object_name.replace(name.to_string());
                let updated = self.with_parameters(|pl, api| tess.update(pl, api));
                self.current_object_name = prev;
                if updated {
                    let geom = Arc::new(Geometry::from_tesselatable(tess));
                    self.register_geometry(name.to_string(), geom.clone());
                    self.add_geometry(name, geom);
                    return true;
                }
                UI::print_error(Module::GEOM, format!("Geometry '{}' update failed", name));
                return false;
            }
        }

        {
            let prim_plugins = PluginRegistry::primitive_plugins().lock().unwrap();
            if let Some(mut prim) = prim_plugins.create_object(geometry_type) {
                UI::print_detailed(Module::API, format!("Updating geometry object \"{}\"", name));
                let prev = self.current_object_name.replace(name.to_string());
                let updated = self.with_parameters(|pl, api| prim.update(pl, api));
                self.current_object_name = prev;
                if updated {
                    let geom = Arc::new(Geometry::from_primitives(Arc::from(prim)));
                    self.register_geometry(name.to_string(), geom.clone());
                    self.add_geometry(name, geom);
                    return true;
                }
                UI::print_error(Module::GEOM, format!("Primitive geometry '{}' update failed", name));
                return false;
            }
        }

        self.warn_unknown_plugin("geometry", geometry_type);
        false
    }

    pub fn create_instance(&mut self, name: &str) -> bool {
        let mut instance = Instance::new();
        UI::print_detailed(Module::API, format!("Updating instance object \"{}\"", name));
        let updated = self.with_parameters(|pl, api| instance.update(pl, api));
        if updated {
            let inst_arc = Arc::new(instance);
            self.register_instance(name.to_string(), inst_arc.clone());
            self.add_instance(name, inst_arc);
            return true;
        }
        UI::print_error(Module::GEOM, format!("Instance '{}' update failed", name));
        false
    }

    pub fn create_camera(&mut self, name: &str, lens_type: &str) -> bool {
        let plugins = PluginRegistry::camera_lens_plugins().lock().unwrap();
        if let Some(lens) = plugins.create_object(lens_type) {
            let mut camera = Camera::new(lens);
            UI::print_detailed(Module::API, format!("Updating camera object \"{}\"", name));
            let updated = self.with_parameters(|pl, api| camera.update(pl, api));
            if updated {
                let cam_arc = Arc::new(camera);
                self.register_camera(name.to_string(), cam_arc.clone());
                self.add_camera(name, cam_arc);
                return true;
            }
            UI::print_error(Module::CAM, format!("Camera '{}' update failed", name));
            return false;
        }
        self.warn_unknown_plugin("camera", lens_type);
        false
    }

    /// Parameter helper for colorspace-tagged color data (sRGB linear/nonlinear, XYZ, spectrum, etc.).
    pub fn parameter_color_data(&mut self, name: &str, colorspace: Option<&str>, data: &[f32]) -> bool {
        self.parameter_list.add_color_from_data(name, colorspace, data)
    }

    /// Convenience helper for plain RGB triples in the internal colorspace (sRGB linear).
    pub fn parameter_color_rgb(&mut self, name: &str, r: f32, g: f32, b: f32) -> bool {
        self.parameter_color_data(name, Some(ColorFactory::get_internal_colorspace()), &[r, g, b])
    }

    // ---------------------------------------------------------------------
    // Display helpers
    // ---------------------------------------------------------------------
    /// Create a display based on an output filename extension; falls back to buffer display if unknown.
    pub fn make_display(&self, width: usize, height: usize, output_filename: Option<&str>, exposure_stops: f32) -> Box<dyn Display> {
        if let Some(name) = output_filename {
            if let Some(fd) = FileDisplay::from_filename(width, height, name, exposure_stops) {
                return Box::new(fd);
            }
        }
        Box::new(BufferDisplay::new(width, height))
    }

    pub fn register_geometry(&mut self, name: impl Into<String>, geometry: Arc<Geometry>) {
        self.geometries.insert(name.into(), geometry);
    }

    pub fn lookup_geometry(&self, name: &str) -> Option<Arc<Geometry>> {
        self.geometries.get(name).cloned()
    }

    pub fn register_shader(&mut self, name: impl Into<String>, shader: Arc<dyn Shader>) {
        self.shaders.insert(name.into(), shader);
    }

    pub fn lookup_shader(&self, name: &str) -> Option<Arc<dyn Shader>> {
        self.shaders.get(name).cloned()
    }

    pub fn register_modifier(&mut self, name: impl Into<String>, modifier: Arc<dyn Modifier>) {
        self.modifiers.insert(name.into(), modifier);
    }

    pub fn lookup_modifier(&self, name: &str) -> Option<Arc<dyn Modifier>> {
        self.modifiers.get(name).cloned()
    }

    pub fn register_light(&mut self, name: impl Into<String>, light: Arc<dyn LightSource>) {
        self.lights.insert(name.into(), light);
    }

    pub fn lookup_light(&self, name: &str) -> Option<Arc<dyn LightSource>> {
        self.lights.get(name).cloned()
    }

    pub fn register_camera(&mut self, name: impl Into<String>, camera: Arc<Camera>) {
        self.cameras.insert(name.into(), camera);
    }

    pub fn lookup_camera(&self, name: &str) -> Option<Arc<Camera>> {
        self.cameras.get(name).cloned()
    }

    pub fn register_instance(&mut self, name: impl Into<String>, instance: Arc<Instance>) {
        self.instances.insert(name.into(), instance);
    }

    pub fn lookup_instance(&self, name: &str) -> Option<Arc<Instance>> {
        self.instances.get(name).cloned()
    }

    /// Rebuild scene instance and light lists from the render object map.
    pub fn rebuild_scene_lists(&mut self) {
        self.render_objects.update_scene(&mut self.scene);
    }

    /// Set the active camera on the scene by name if present.
    pub fn set_scene_camera(&mut self, name: Option<&str>) {
        if let Some(cam_name) = name {
            if let Some(cam) = self.render_objects.lookup_camera(cam_name) {
                self.scene.set_camera(Some(cam));
                return;
            }
        }
        self.scene.set_camera(None);
    }
}
