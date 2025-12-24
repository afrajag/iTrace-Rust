use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use crate::core::{AccelerationStructure, AccelerationStructureFactory, Camera, Display, ImageSampler, Instance, InstanceList, IntersectionState, LightServer, LightSource, Options, PhotonStore, PrimitiveList, Ray, ShadingCache, ShadingState, Statistics};
use crate::image::Color;
use crate::math::{BoundingBox, MathUtils};
use crate::system::{Module, Timer, UI};

/// Scene container with acceleration, baking, and lighting control.
#[derive(Clone)]
pub struct Scene {
    instance_list: InstanceList,
    infinite_instance_list: InstanceList,
    lights: Vec<Arc<dyn LightSource>>,
    camera: Option<Arc<Camera>>,
    accel_type: String,
    int_accel: Arc<dyn AccelerationStructure>,
    baking_view_dependent: bool,
    baking_instance: Option<Arc<Instance>>,
    baking_primitives: Option<Arc<dyn PrimitiveList>>,
    baking_accel: Option<Arc<dyn AccelerationStructure>>,
    rebuild_accel: bool,
    image_width: i32,
    image_height: i32,
    threads: i32,
    low_priority: bool,
    #[allow(dead_code)]
    light_server: Arc<LightServer>,
    stats: Arc<Mutex<Statistics>>,
}

// Limit slow-ray logs to avoid flooding.
static SLOW_CAMERA_LOGS: AtomicUsize = AtomicUsize::new(0);
static SLOW_LIGHT_LOGS: AtomicUsize = AtomicUsize::new(0);
const SLOW_LOG_LIMIT: usize = 64;
const SLOW_CAMERA_NS: u64 = 2_000_000; // 2 ms
const SLOW_LIGHT_NS: u64 = 5_000_000;  // 5 ms

impl Default for Scene {
    fn default() -> Self {
        Self {
            instance_list: InstanceList::default(),
            infinite_instance_list: InstanceList::default(),
            lights: Vec::new(),
            camera: None,
            accel_type: "auto".to_string(),
            int_accel: Arc::from(AccelerationStructureFactory::create(Some("auto"), 0, true)),
            baking_view_dependent: false,
            baking_instance: None,
            baking_primitives: None,
            baking_accel: None,
            rebuild_accel: true,
            image_width: 640,
            image_height: 480,
            threads: 0,
            low_priority: true,
            light_server: Arc::new(LightServer::new()),
            stats: Arc::new(Mutex::new(Statistics::default())),
        }
    }
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn image_width(&self) -> i32 {
        self.image_width
    }

    pub fn image_height(&self) -> i32 {
        self.image_height
    }

    pub fn accel_type_name(&self) -> &str {
        &self.accel_type
    }

    pub fn set_instance_lists(&mut self, instances: Vec<Arc<Instance>>, infinite_instances: Vec<Arc<Instance>>) {
        self.instance_list = InstanceList::new(instances);
        self.infinite_instance_list = InstanceList::new(infinite_instances);
        self.rebuild_accel = true;
    }

    pub fn set_light_list(&mut self, lights: Vec<Arc<dyn LightSource>>) {
        self.lights = lights;
        Arc::make_mut(&mut self.light_server).set_lights(self.lights.clone());
        self.create_area_light_instances();
        self.rebuild_accel = true;
    }

    pub fn set_shader_override(&mut self, shader: Option<Arc<dyn crate::core::Shader>>, photon_override: bool) {
        Arc::make_mut(&mut self.light_server).set_shader_override(shader, photon_override);
    }

    pub fn set_baking_instance(&mut self, instance: Option<Arc<Instance>>, view_dependent: bool) {
        self.baking_instance = instance.clone();
        self.baking_primitives = instance.and_then(|i| i.get_baking_primitives());
        self.baking_view_dependent = view_dependent;
        self.baking_accel = None;
    }

    pub fn set_camera(&mut self, camera: Option<Arc<Camera>>) {
        self.camera = camera;
    }

    pub fn camera(&self) -> Option<Arc<Camera>> {
        self.camera.clone()
    }

    pub fn lights(&self) -> &[Arc<dyn LightSource>] { &self.lights }
    pub fn instances(&self) -> &[Arc<Instance>] { self.instance_list.instances() }
    pub fn infinite_instances(&self) -> &[Arc<Instance>] { self.infinite_instance_list.instances() }

    pub fn set_resolution(&mut self, w: i32, h: i32) {
        self.image_width = w;
        self.image_height = h;
    }

    pub fn resolution(&self) -> (i32, i32) {
        (self.image_width, self.image_height)
    }

    pub fn threads(&self) -> usize {
        if self.threads <= 0 {
            std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
        } else {
            self.threads as usize
        }
    }

    pub fn low_priority(&self) -> bool { self.low_priority }
    #[inline]
    pub fn resolve_instance(&self, ptr: *const Instance) -> Option<Arc<Instance>> {
        if ptr.is_null() {
            return None;
        }
        for inst in self
            .infinite_instance_list
            .instances()
            .iter()
            .chain(self.infinite_instance_list.light_instances().iter())
            .chain(self.instance_list.instances().iter())
            .chain(self.instance_list.light_instances().iter())
        {
            if Arc::as_ptr(inst) == ptr {
                return Some(inst.clone());
            }
        }
        None
    }

    pub fn thread_priority(&self) -> i32 { if self.low_priority { 1 } else { 0 } }

    pub fn light_server(&self) -> Arc<LightServer> { self.light_server.clone() }

    pub fn stats(&self) -> Arc<Mutex<Statistics>> { self.stats.clone() }

    pub fn get_bounds(&self) -> Option<BoundingBox> {
        <InstanceList as PrimitiveList>::get_world_bounds(&self.instance_list, None)
    }

    pub fn trace(&self, ray: &mut Ray, state: &mut IntersectionState) {
        state.num_rays += 1;
        state.instance = std::ptr::null();
        state.current = std::ptr::null();
        for inst in self.infinite_instance_list.instances().iter().chain(self.infinite_instance_list.light_instances().iter()) {
            inst.intersect(ray, state);
            state.current = std::ptr::null();
        }
        // accelerated intersect for regular instances (plus any finite area lights)
        self.int_accel.intersect(ray, state);
    }

    pub fn trace_shadow(&self, ray: &mut Ray, state: &mut IntersectionState) -> Color {
        state.num_shadow_rays += 1;
        // Shadow rays should only test *occluding* scene geometry.
        // Do not intersect infinite instances (including infinite light instances such as IBL/SunSky
        // environment primitives), otherwise the environment would incorrectly occlude every shadow ray.
        state.instance = std::ptr::null();
        state.current = std::ptr::null();
        self.int_accel.intersect(ray, state);
        if crate::core::probe::trace_probe_active() {
            UI::print_info(
                Module::SCENE,
                format!(
                        "PROBE shadow-trace hit={} tmax={:.9} inst={:p} id={} ",
                    state.hit(),
                    ray.get_max(),
                    state.instance_ptr(),
                    state.id
                ),
            );
        }
        if state.hit() { Color::WHITE } else { Color::BLACK }
    }

    pub fn accumulate_stats(&self, state: &IntersectionState) {
        if let Ok(mut s) = self.stats.lock() {
            s.accumulate_state(state);
        }
    }

    pub fn accumulate_cache_stats(&self, cache: &ShadingCache) {
        if let Ok(mut s) = self.stats.lock() {
            s.accumulate_cache_from(cache);
        }
    }

    /// Clamp resolution and log stats similar to Java preflight.
    pub fn preflight(&mut self, options: &mut Options) {
        let mut w = options.get_int("resolutionX", 640);
        let mut h = options.get_int("resolutionY", 480);
        w = MathUtils::clamp_i(w, 1, 1 << 14);
        h = MathUtils::clamp_i(h, 1, 1 << 14);
        self.set_resolution(w, h);
        self.threads = options.get_int("threads", self.threads);
        self.low_priority = options.get_bool("threads.lowPriority", self.low_priority);
        if let Some(accel) = options.get_optional_string("accel") {
            self.accel_type = accel;
            self.rebuild_accel = true;
        }
        UI::print_info(Module::SCENE, format!("Resolution: {} x {}", w, h));
        if let Some(bounds) = self.get_bounds() {
            UI::print_info(Module::SCENE, format!("Scene bounds: {}", bounds));
        }
    }


    /// Full render entrypoint: configure light server, prepare sampler, and render to the display.
    pub fn render(&mut self, options: &mut Options, sampler: &mut dyn ImageSampler, display: &mut dyn Display) -> bool {
        if let Ok(mut s) = self.stats.lock() {
            s.reset();
        }

        // baking setup mirrors Java: build baking primitives/accel every render when requested
        if let Some(inst) = self.baking_instance.clone() {
            UI::print_detailed(Module::SCENE, "Creating primitives for lightmapping ...");
            self.baking_primitives = inst.get_baking_primitives();
            if self.baking_primitives.is_none() {
                UI::print_error(Module::SCENE, "Lightmap baking is not supported for the given instance.");
                return false;
            }
            let prims = self.baking_primitives.as_ref().unwrap().clone();
            let n = prims.get_num_primitives();
            UI::print_info(Module::SCENE, format!("Building acceleration structure for lightmapping ({} num primitives) ...", n));
            let mut accel = AccelerationStructureFactory::create(Some("auto"), n, true);
            accel.build(prims);
            self.baking_accel = Some(Arc::from(accel));
        } else {
            self.baking_primitives = None;
            self.baking_accel = None;
        }
        self.baking_view_dependent = options.get_bool("baking.viewdep", self.baking_view_dependent);

        if (self.baking_instance.is_some() && self.baking_view_dependent && self.camera.is_none())
            || (self.baking_instance.is_none() && self.camera.is_none())
        {
            UI::print_error(Module::CAM, "No camera set for render");
            return false;
        }

        // resolution / threads / accel selection
        let mut w = options.get_int("resolutionX", 640);
        let mut h = options.get_int("resolutionY", 480);
        w = MathUtils::clamp_i(w, 1, 1 << 14);
        h = MathUtils::clamp_i(h, 1, 1 << 14);
        self.set_resolution(w, h);
        self.threads = options.get_int("threads", self.threads);
        self.low_priority = options.get_bool("threads.lowPriority", self.low_priority);
        if let Some(accel) = options.get_optional_string("accel") {
            if accel != self.accel_type {
                self.rebuild_accel = true;
                self.accel_type = accel;
            }
        }

        self.create_area_light_instances();
        ShadingState::init(options);

        if UI::java_log_style() {
            UI::print_info(Module::API, "Building scene instance list for rendering ...");
            UI::print_info(Module::API, "Building scene light list for rendering ...");
        }


        let finite_instances = self.instance_list.instances().len() as i64;
        let finite_light_instances = self.instance_list.light_instances().len() as i64;
        let infinite_instances = self.infinite_instance_list.instances().len() as i64;
        let infinite_light_instances = self.infinite_instance_list.light_instances().len() as i64;

        UI::print_info(Module::SCENE, "Scene stats:".to_string());
        if UI::java_log_style() {
            UI::print_info(Module::SCENE, format!("  * Infinite instances:  {}", infinite_instances + infinite_light_instances));
            UI::print_info(Module::SCENE, format!("  * Instances:           {}", finite_instances + finite_light_instances));
            // Match Java: primitives are tessellated lazily; initial preflight shows 0.
            UI::print_info(Module::SCENE, "  * Primitives:          0".to_string());
            UI::print_info(Module::SCENE, format!("  * Instance accel:      {}", self.accel_type));
        } else {
            let mut num_primitives: i64 = 0;
            for inst in self
                .instance_list
                .instances()
                .iter()
                .chain(self.instance_list.light_instances())
                .chain(self.infinite_instance_list.instances())
                .chain(self.infinite_instance_list.light_instances())
            {
                num_primitives += inst.get_num_primitives() as i64;
            }
            UI::print_info(Module::SCENE, format!(
                "  * Infinite instances:  {} (lights: {})",
                infinite_instances + infinite_light_instances,
                infinite_light_instances
            ));
            UI::print_info(Module::SCENE, format!(
                "  * Instances:           {} (lights: {})",
                finite_instances + finite_light_instances,
                finite_light_instances
            ));
            UI::print_info(Module::SCENE, format!("  * Primitives:          {}", num_primitives));
            let instance_prims = self.instance_list.get_num_primitives();
            let accel_effective_name = if self.accel_type == "auto" {
                if instance_prims > 20_000_000 { "uniformgrid" }
                else if instance_prims > 2_000_000 { "bih" }
                else if instance_prims > 1 { "kdtree" }
                else { "null" }
            } else {
                self.accel_type.as_str()
            };
            UI::print_info(Module::SCENE, format!("  * Instance accel:      {} (resolved: {})", self.accel_type, accel_effective_name));
        }

        // Match Java: build instance acceleration right after scene stats.
        if UI::java_log_style() {
            self.ensure_accel();
        }

        if let Some(bounds) = self.get_bounds() {
            UI::print_info(Module::SCENE, format!("  * Scene bounds:        {}", bounds));
            UI::print_info(Module::SCENE, format!("  * Scene center:        {}", bounds.center()));
            UI::print_info(Module::SCENE, format!("  * Scene diameter:      {:.2}", bounds.extents().length()));
        }
        UI::print_info(Module::SCENE, format!("  * Lightmap bake:       {}", if self.baking_instance.is_some() { if self.baking_view_dependent { "view" } else { "ortho" } } else { "off" }));

        // Non-Java log mode keeps the old behavior (accel ensured earlier via primitive counting).
        if !UI::java_log_style() {
            self.ensure_accel();
        }

        let scene_clone = self.clone();
        if !Arc::make_mut(&mut self.light_server).build(options, &scene_clone) {
            UI::print_error(Module::LIGHT, "Light server build failed");
            return false;
        }

        UI::print_info(Module::SCENE, "Rendering ...".to_string());

        if !sampler.prepare(options, self, self.image_width, self.image_height) {
            UI::print_error(Module::IMG, "Image sampler failed to prepare");
            return false;
        }
        if let Ok(mut s) = self.stats.lock() {
            s.set_resolution(self.image_width, self.image_height);
        }

        let mut timer = Timer::default();
        timer.start();
        sampler.render(display);
        timer.end();

        if let Ok(s) = self.stats.lock() {
            // Report stats in two ways:
            // - IntersectionState-accumulated (matches Java's definition/source and is comparable)
            // - LightServer atomics (captures rays traced via pooled IntersectionStates)
            //
            // Note: in most render paths, secondary rays reuse the per-thread IntersectionState,
            // so the two views can legitimately match.
            let ist = s.clone();
            let mut ls = ist.clone();
            ls.override_from_light_server(self.light_server.ray_stats_snapshot());

            ist.display_named("Raytracing stats (IntersectionState)");
            if ls != ist {
                ls.display_named("Raytracing stats (LightServer)");
            } else {
                UI::print_info(Module::SCENE, "  * LightServer counters match IntersectionState for this render".to_string());
            }
        }
        self.light_server.show_stats();

        #[cfg(feature = "phase_timing")]
        crate::core::profile::report_and_reset_with_rays(Some(self.light_server.ray_stats_snapshot()));

        self.remove_area_light_instances();
        self.baking_primitives = None;
        self.baking_accel = None;
        UI::print_info(Module::SCENE, "Done.".to_string());
        true
    }

    /// Minimal photon tracing hook used by GI engines and photon maps.
    pub fn calculate_photons(&self, map: &mut (dyn PhotonStore + 'static), kind: &str, seed: i32, options: &mut Options) -> bool {
        if self.lights.is_empty() {
            UI::print_error(Module::LIGHT, format!("Unable to trace {} photons, no lights in scene", kind));
            return false;
        }
        let bounds = self.get_bounds().unwrap_or_else(BoundingBox::new_empty);
        map.prepare(options, &bounds);
        let num_emit = map.num_emit();
        if num_emit <= 0 {
            UI::print_error(Module::LIGHT, format!("Photon mapping enabled, but no {} photons to emit", kind));
            return false;
        }
        UI::print_info(Module::LIGHT, format!("Tracing {} photons ({} requested) ...", kind, num_emit));
        if !self.light_server.trace_photons(self, map, seed) {
            UI::print_error(Module::LIGHT, format!("Failed to trace {} photons", kind));
            return false;
        }
        map.init();
        true
    }

    /// Radiance query through pixel space with optional shading cache.
    pub fn get_radiance(
        &self,
        istate: &mut IntersectionState,
        rx: f32,
        ry: f32,
        lens_u: f64,
        lens_v: f64,
        time: f64,
        instance: i32,
        dim: i32,
        cache: Option<&mut ShadingCache>,
    ) -> Option<ShadingState> {
        let camera = self.camera.as_ref()?;
        istate.num_eye_rays += 1;
        let scene_time = camera.get_time(time as f32);

        if self.baking_primitives.is_none() {
            let cam_start = Instant::now();
            let ray = camera.get_ray(rx, ry, self.image_width, self.image_height, lens_u, lens_v, scene_time)?;
            let cam_elapsed = cam_start.elapsed().as_nanos() as u64;
            if cam_elapsed >= SLOW_CAMERA_NS {
                let logged = SLOW_CAMERA_LOGS.fetch_add(1, Ordering::Relaxed);
                if logged < SLOW_LOG_LIMIT {
                    UI::print_detailed(Module::SCENE, format!("Slow camera ray {:.2} ms at pixel ({:.2}, {:.2})", cam_elapsed as f64 / 1_000_000.0, rx, ry));
                }
            }

            let light_start = Instant::now();
            let res = self.light_server.get_radiance(self, rx, ry, scene_time, instance, dim, ray, istate, cache);
            let light_elapsed = light_start.elapsed().as_nanos() as u64;
            if light_elapsed >= SLOW_LIGHT_NS {
                let logged = SLOW_LIGHT_LOGS.fetch_add(1, Ordering::Relaxed);
                if logged < SLOW_LOG_LIMIT {
                    UI::print_detailed(Module::LIGHT, format!("Slow light_server {:.2} ms at pixel ({:.2}, {:.2})", light_elapsed as f64 / 1_000_000.0, rx, ry));
                }
            }
            res
        } else {
            let mut ray = Ray::new(rx / self.image_width as f32, ry / self.image_height as f32, -1.0, 0.0, 0.0, 1.0);
            self.trace_bake(&mut ray, istate);
            if !istate.hit() {
                return None;
            }
            let inst_ptr = self.baking_instance.as_ref().map(Arc::as_ptr).unwrap_or(std::ptr::null());
            let mut state = ShadingState::from_intersection(istate, inst_ptr, ray);
            state.set_raster(rx, ry);
            // Baking path: avoid allocating/cloning Arcs; pointers remain valid during render.
            state.set_scene_ptr(Some(self as *const Scene));
            state.set_light_server_ptr(Some(Arc::as_ptr(&self.light_server)));
            state.set_qmc(instance, dim);
            if let Some(prims) = &self.baking_primitives {
                prims.prepare_shading_state(&mut state);
                if self.baking_view_dependent {
                    let p = state.point().cloned().unwrap_or_default();
                    state.set_ray(camera.get_ray_to(&p, scene_time));
                } else {
                    if let (Some(p), Some(mut n)) = (state.point().cloned(), state.normal().cloned()) {
                        n.negate();
                        let mut incoming = Ray::from_point_dir(&p, &n);
                        incoming.set_max(1.0);
                        state.set_ray(incoming);
                    }
                }
            }
            self.light_server.shade_bake_result(state)
        }
    }

    /// Arc-based variant of `get_radiance()` which avoids cloning the full `Scene` / `LightServer`
    /// for every ray. Multi-threaded renderers should prefer this.
    pub fn get_radiance_arc(
        scene: &Arc<Scene>,
        istate: &mut IntersectionState,
        rx: f32,
        ry: f32,
        lens_u: f64,
        lens_v: f64,
        time: f64,
        instance: i32,
        dim: i32,
        cache: Option<&mut ShadingCache>,
    ) -> Option<ShadingState> {
        let camera = scene.camera.as_ref()?;
        istate.num_eye_rays += 1;
        let scene_time = camera.get_time(time as f32);

        if scene.baking_primitives.is_none() {
            let ray = camera.get_ray(rx, ry, scene.image_width, scene.image_height, lens_u, lens_v, scene_time)?;
            crate::core::LightServer::get_radiance_arc(&scene.light_server, scene, rx, ry, scene_time, instance, dim, ray, istate, cache)
        } else {
            let mut ray = Ray::new(rx / scene.image_width as f32, ry / scene.image_height as f32, -1.0, 0.0, 0.0, 1.0);
            scene.trace_bake(&mut ray, istate);
            if !istate.hit() {
                return None;
            }
            let inst_ptr = scene.baking_instance.as_ref().map(Arc::as_ptr).unwrap_or(std::ptr::null());
            let mut state = ShadingState::from_intersection(istate, inst_ptr, ray);
            state.set_raster(rx, ry);
            // Baking path: avoid per-hit Arc cloning.
            state.set_scene_ptr(Some(Arc::as_ptr(scene)));
            state.set_light_server_ptr(Some(Arc::as_ptr(&scene.light_server)));
            state.set_qmc(instance, dim);
            if let Some(prims) = &scene.baking_primitives {
                prims.prepare_shading_state(&mut state);
                if scene.baking_view_dependent {
                    let p = state.point().cloned().unwrap_or_default();
                    state.set_ray(camera.get_ray_to(&p, scene_time));
                } else {
                    if let (Some(p), Some(mut n)) = (state.point().cloned(), state.normal().cloned()) {
                        n.negate();
                        let mut incoming = Ray::from_point_dir(&p, &n);
                        incoming.set_max(1.0);
                        state.set_ray(incoming);
                    }
                }
            }
            scene.light_server.shade_bake_result(state)
        }
    }

    fn ensure_accel(&mut self) {
        if self.rebuild_accel {
            let plist = Arc::new(self.instance_list.clone());
            // Match Java: instance acceleration is built over objects (instances), not triangle primitives.
            let mut accel = AccelerationStructureFactory::create(Some(self.accel_type.as_str()), plist.get_num_primitives(), false);
            accel.build(plist);
            self.int_accel = Arc::from(accel);
            self.rebuild_accel = false;
        }
    }

    fn trace_bake(&self, ray: &mut Ray, state: &mut IntersectionState) {
        state.current = self.baking_instance.as_ref().map(Arc::as_ptr).unwrap_or(std::ptr::null());
        state.instance = std::ptr::null();
        if let Some(accel) = &self.baking_accel {
            accel.intersect(ray, state);
        }
    }

    fn create_area_light_instances(&mut self) {
        let mut infinite_area_lights: Vec<Arc<Instance>> = Vec::new();
        let mut area_lights: Vec<Arc<Instance>> = Vec::new();

        for l in &self.lights {
            if let Some(light_inst) = l.create_instance() {
                let inst = Arc::new(light_inst);
                if inst.get_bounds().is_none() {
                    infinite_area_lights.push(inst);
                } else {
                    area_lights.push(inst);
                }
            }
        }

        if !infinite_area_lights.is_empty() {
            self.infinite_instance_list.add_light_source_instances(infinite_area_lights);
        } else {
            self.infinite_instance_list.clear_light_sources();
        }

        if !area_lights.is_empty() {
            self.instance_list.add_light_source_instances(area_lights);
            self.rebuild_accel = true;
        } else {
            self.instance_list.clear_light_sources();
        }
    }

    fn remove_area_light_instances(&mut self) {
        self.infinite_instance_list.clear_light_sources();
        self.instance_list.clear_light_sources();
    }
}
