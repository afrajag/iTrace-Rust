use std::cell::UnsafeCell;
use std::sync::{Arc, Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};

use crate::core::{GIEngine, IntersectionState, LightSource, Options, PhotonStore, Scene, Shader, ShadingState};
use crate::core::CausticPhotonMapInterface;
use crate::plugin_registry::PluginRegistry;
use crate::system::{Module, UI};
use crate::system::Timer;
use crate::image::Color;
use crate::math::{qmc, Vector3, BoundingBox};
use crate::core::parameter::gi::GlobalIlluminationParameter;
// GI engines are resolved via the plugin registry; imports kept minimal.

thread_local! {
    // Reuse IntersectionState objects per thread to avoid repeatedly initializing
    // the large fixed-size arrays inside IntersectionState on secondary rays.
    // This is safe for recursion because we pop/push owned values.
    static ISTATE_POOL: UnsafeCell<Vec<IntersectionState>> = UnsafeCell::new(Vec::new());
}

/// Lighting controller; currently a scaffold awaiting full GI/photon implementations.
#[derive(Clone)]
pub struct LightServer {
    lights: Vec<Arc<dyn LightSource>>,
    shader_override: Option<Arc<dyn Shader>>,
    shader_override_photons: bool,
    max_diffuse_depth: i32,
    max_reflection_depth: i32,
    max_refraction_depth: i32,
    num_light_samples: usize,
    gi_engine: Option<Arc<dyn GIEngine>>,
    gi_engine_name: String,
    caustic_photon_map: Option<Arc<dyn CausticPhotonMapInterface>>,
    caustic_name: Option<String>,
    photon_counter: Arc<AtomicI32>,
    stats: Arc<LightServerStats>,
}

#[derive(Default)]
struct LightServerStats {
    eye_rays: AtomicI64,
    shadow_rays: AtomicI64,
    reflection_rays: AtomicI64,
    glossy_rays: AtomicI64,
    refraction_rays: AtomicI64,
    total_rays: AtomicI64,
    last_photon_trace: AtomicI32,
}

impl LightServerStats {
    fn reset(&self) {
        self.eye_rays.store(0, Ordering::SeqCst);
        self.shadow_rays.store(0, Ordering::SeqCst);
        self.reflection_rays.store(0, Ordering::SeqCst);
        self.glossy_rays.store(0, Ordering::SeqCst);
        self.refraction_rays.store(0, Ordering::SeqCst);
        self.total_rays.store(0, Ordering::SeqCst);
        self.last_photon_trace.store(0, Ordering::SeqCst);
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct RayStatsSnapshot {
    pub eye_rays: u64,
    pub shadow_rays: u64,
    pub reflection_rays: u64,
    pub glossy_rays: u64,
    pub refraction_rays: u64,
    pub total_rays: u64,
}

impl LightServer {
    fn probe_pixel() -> Option<(i32, i32)> {
        static PROBE: OnceLock<Option<(i32, i32)>> = OnceLock::new();
        *PROBE.get_or_init(|| {
            let v = std::env::var("ITRACE_PROBE_PIXEL").ok()?;
            let mut it = v.split(',');
            let x = it.next()?.trim().parse::<i32>().ok()?;
            let y = it.next()?.trim().parse::<i32>().ok()?;
            Some((x, y))
        })
    }

    #[inline]
    fn probe_matches(scene: &Scene, rx: f32, ry: f32) -> bool {
        Self::probe_pixel().is_some_and(|(px, py)| {
            // Scene.get_radiance()/camera rays use raster coordinates at pixel centers
            // (x + 0.5, y + 0.5). Use floor() to convert back to pixel indices.
            let cam_x = rx.floor() as i32;
            let cam_y = ry.floor() as i32;
            let img_y = scene.image_height() - 1 - cam_y;
            cam_x == px && img_y == py
        })
    }

    #[inline]
    pub(crate) fn with_pooled_istate<R>(f: impl FnOnce(&mut IntersectionState) -> R) -> R {
        #[cfg(feature = "phase_timing")]
        let _p_setup = crate::core::profile::scope(crate::core::profile::Phase::IStatePoolSetup);

        let mut istate = ISTATE_POOL
            .with(|pool| unsafe { (&mut *pool.get()).pop() })
            .unwrap_or_else(IntersectionState::new);

        // Reset hit-specific fields.
        istate.reset_hit_fields();

        #[cfg(feature = "phase_timing")]
        drop(_p_setup);

        let result = f(&mut istate);

        #[cfg(feature = "phase_timing")]
        let _p_return = crate::core::profile::scope(crate::core::profile::Phase::IStatePoolReturn);
        ISTATE_POOL.with(|pool| unsafe { (&mut *pool.get()).push(istate) });
        #[cfg(feature = "phase_timing")]
        drop(_p_return);
        result
    }

    pub fn new() -> Self {
        Self {
            lights: Vec::new(),
            shader_override: None,
            shader_override_photons: false,
            max_diffuse_depth: 1,
            max_reflection_depth: 4,
            max_refraction_depth: 4,
            num_light_samples: 0,
            gi_engine: None,
            gi_engine_name: GlobalIlluminationParameter::TYPE_NONE.to_string(),
            caustic_photon_map: None,
            caustic_name: None,
            photon_counter: Arc::new(AtomicI32::new(0)),
            stats: Arc::new(LightServerStats::default()),
        }
    }

    pub fn set_lights(&mut self, lights: Vec<Arc<dyn LightSource>>) {
        self.lights = lights;
    }

    pub fn set_shader_override(&mut self, shader: Option<Arc<dyn Shader>>, photon_override: bool) {
        self.shader_override = shader;
        self.shader_override_photons = photon_override;
    }

    pub fn build(&mut self, options: &mut Options, scene: &Scene) -> bool {
        self.stats.reset();
        #[cfg(feature = "phase_timing")]
        crate::core::profile::reset();
        // read options
        self.max_diffuse_depth = options.get_int("depths.diffuse", self.max_diffuse_depth).max(0);
        self.max_reflection_depth = options.get_int("depths.reflection", self.max_reflection_depth).max(0);
        self.max_refraction_depth = options.get_int("depths.refraction", self.max_refraction_depth).max(0);

        let mut num_light_samples: i32 = 0;
        for l in &self.lights {
            num_light_samples += l.get_num_samples().max(0);
        }
        self.num_light_samples = num_light_samples.max(0) as usize;

        let mut timer = Timer::default();
        timer.start();

        // GI engine selection (plugin-based)
        let gi_name = options
            .get_string(GlobalIlluminationParameter::PARAM_ENGINE, Some(GlobalIlluminationParameter::TYPE_NONE.to_string()))
            .or_else(|| options.get_string("gi.engine", Some(GlobalIlluminationParameter::TYPE_NONE.to_string())))
            .unwrap_or_else(|| GlobalIlluminationParameter::TYPE_NONE.to_string());
        self.gi_engine_name = gi_name.clone();
        self.gi_engine = if gi_name == GlobalIlluminationParameter::TYPE_NONE {
            None
        } else {
            let plugins = PluginRegistry::gi_engine_plugins().lock().unwrap();
            if let Some(mut engine) = plugins.create_object(&gi_name) {
                if !engine.init(options, scene) {
                    UI::print_error(Module::LIGHT, format!("GI engine '{}' failed to initialize", gi_name));
                    None
                } else {
                    Some(Arc::from(engine))
                }
            } else {
                UI::print_warning(Module::LIGHT, format!("Unknown GI engine '{}' - GI disabled", gi_name));
                None
            }
        };

        // Caustic photon map selection
        let caustics = options.get_string("caustics", None);
        self.caustic_name = caustics.clone();
        self.caustic_photon_map = None;
        if let Some(name) = caustics.as_ref() {
            let plugins = PluginRegistry::caustic_photon_map_plugins().lock().unwrap();
            if let Some(mut map) = plugins.create_object(name) {
                if !self.calculate_photons(map.as_mut(), "caustic", 0, options, scene) {
                    return false;
                }
                self.caustic_photon_map = Some(Arc::from(map));
            } else {
                UI::print_warning(Module::LIGHT, format!("Unknown caustic photon map '{}' - caustics disabled", name));
            }
        }

        timer.end();
        UI::print_info(Module::LIGHT, format!("Light Server stats:"));
        UI::print_info(Module::LIGHT, format!("  * Light sources found: {}", self.lights.len()));
        UI::print_info(Module::LIGHT, format!("  * Light samples:       {}", num_light_samples));
        UI::print_info(Module::LIGHT, format!("  * Max raytrace depth:"));
        UI::print_info(Module::LIGHT, format!("      - Diffuse          {}", self.max_diffuse_depth));
        UI::print_info(Module::LIGHT, format!("      - Reflection       {}", self.max_reflection_depth));
        UI::print_info(Module::LIGHT, format!("      - Refraction       {}", self.max_refraction_depth));
        UI::print_info(Module::LIGHT, format!("  * GI engine            {}", if self.gi_engine_name == GlobalIlluminationParameter::TYPE_NONE { "none".to_string() } else { self.gi_engine_name.clone() }));
        UI::print_info(Module::LIGHT, format!("  * Caustics:            {}", self.caustic_name.clone().unwrap_or_else(|| "none".to_string())));
        UI::print_info(Module::LIGHT, format!("  * Shader override:     {}", self.shader_override.is_some()));
        UI::print_info(Module::LIGHT, format!("  * Photon override:     {}", self.shader_override_photons));
        UI::print_info(Module::LIGHT, format!("  * Build time:          {}", timer));
        self.show_stats();
        true
    }

    pub fn num_light_samples(&self) -> usize {
        self.num_light_samples
    }

    /// Trace photons from all lights into the provided photon map (multi-threaded when possible).
    pub fn trace_photons(&self, scene: &Scene, map: &mut dyn PhotonStore, seed: i32) -> bool {
        self.stats.reset();
        if !self.calculate_photon_map(map, "photons", seed, scene, None) {
            return false;
        }
        // Java builds photon map and calls init() here; calculate_photon_map will do init when invoked via calculate_photons.
        map.init();
        self.stats.last_photon_trace.store(map.num_emit(), Ordering::SeqCst);
        true
    }

    /// Emit a small stats block summarizing the current light server configuration.
    pub fn show_stats(&self) {
    }

    pub fn ray_stats_snapshot(&self) -> RayStatsSnapshot {
        RayStatsSnapshot {
            eye_rays: self.stats.eye_rays.load(Ordering::Relaxed).max(0) as u64,
            shadow_rays: self.stats.shadow_rays.load(Ordering::Relaxed).max(0) as u64,
            reflection_rays: self.stats.reflection_rays.load(Ordering::Relaxed).max(0) as u64,
            glossy_rays: self.stats.glossy_rays.load(Ordering::Relaxed).max(0) as u64,
            refraction_rays: self.stats.refraction_rays.load(Ordering::Relaxed).max(0) as u64,
            total_rays: self.stats.total_rays.load(Ordering::Relaxed).max(0) as u64,
        }
    }

    fn calculate_photons(
        &self,
        map: &mut dyn CausticPhotonMapInterface,
        kind: &str,
        seed: i32,
        options: &mut Options,
        scene: &Scene,
    ) -> bool {
        let bounds = scene.get_bounds().unwrap_or_else(BoundingBox::new_empty);
        map.prepare(options, &bounds);
        let ok = self.calculate_photon_map(map, kind, seed, scene, Some(options));
        if ok {
            map.init();
        }
        ok
    }

    fn calculate_photon_map(
        &self,
        map: &mut dyn PhotonStore,
        kind: &str,
        seed: i32,
        scene: &Scene,
        options: Option<&mut Options>,
    ) -> bool {
        if self.lights.is_empty() {
            UI::print_error(Module::LIGHT, format!("Unable to trace {} photons, no lights in scene", kind));
            return false;
        }
        let mut histogram: Vec<f32> = Vec::with_capacity(self.lights.len());
        for (idx, l) in self.lights.iter().enumerate() {
            let power = l.get_power().max(0.0);
            if idx == 0 {
                histogram.push(power);
            } else {
                let prev = *histogram.last().unwrap();
                histogram.push(prev + power);
            }
        }
        UI::print_info(Module::LIGHT, format!("Tracing {} photons ...", kind));
        if let Some(opts) = options {
            let bounds = scene.get_bounds().unwrap_or_else(BoundingBox::new_empty);
            map.prepare(opts, &bounds);
        }
        let num_emitted = map.num_emit();
        if num_emitted <= 0 || histogram.last().copied().unwrap_or(0.0) <= 0.0 {
            UI::print_error(Module::LIGHT, format!("Photon mapping enabled, but no {} photons to emit", kind));
            return false;
        }

        UI::task_start(&format!("Tracing {} photons", kind), 0, num_emitted);
        let threads = scene.threads().max(1);
        let delta = ((num_emitted as usize) + threads - 1) / threads;
        let lights = self.lights.clone();
        let histogram = Arc::new(histogram);
        let counter = self.photon_counter.clone();
        counter.store(0, Ordering::Relaxed);
        let canceled = Arc::new(AtomicBool::new(false));

        // Give each thread its own photon store to avoid a single global mutex.
        // Each worker locks its own store once (no contention) and stores photons without any global locking.
        let thread_maps: Arc<Vec<Arc<Mutex<Box<dyn PhotonStore>>>>> = Arc::new(
            (0..threads).map(|_| Arc::new(Mutex::new(map.clone_empty()))).collect(),
        );

        // Share scene/server without deep cloning per photon.
        let scene_arc = Arc::new(scene.clone());
        let server_arc = Arc::new(self.clone());

        let mut photon_timer = Timer::default();
        photon_timer.start();

        // Batch UI progress updates to avoid syscalls in the hot loop.
        let ui_step = (num_emitted / 200).max(1);
        let batch: i32 = 256;
        let last_ui = Arc::new(AtomicI32::new(0));

        std::thread::scope(|scope| {
            for thread_id in 0..threads {
                let lights = lights.clone();
                let histogram = histogram.clone();
                let counter = counter.clone();
                let canceled = canceled.clone();
                let server_arc = server_arc.clone();
                let scene_arc = scene_arc.clone();
                let last_ui = last_ui.clone();
                let thread_maps = thread_maps.clone();
                let start = thread_id * delta;
                let end = ((thread_id + 1) * delta).min(num_emitted as usize);
                let local_map = thread_maps[thread_id].clone();

                scope.spawn(move || {
                    let mut istate = IntersectionState::new();
                    let mut local_map = local_map.lock().unwrap();
                    let mut local_done: i32 = 0;
                    for i in start..end {
                        if UI::task_canceled() {
                            canceled.store(true, Ordering::Relaxed);
                            return;
                        }

                        local_done += 1;
                        if local_done >= batch {
                            let now = counter.fetch_add(local_done, Ordering::Relaxed) + local_done;
                            local_done = 0;
                            let prev = last_ui.load(Ordering::Relaxed);
                            if now.saturating_sub(prev) >= ui_step {
                                if last_ui.compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                                    UI::task_update(now);
                                }
                            }
                        }

                        let qmc_i = i as i32 + seed;
                        let total_power = *histogram.last().unwrap();
                        let rand = qmc::halton(0, qmc_i) * total_power as f64;
                        let mut j = 0;
                        while j < histogram.len() && rand >= histogram[j] as f64 {
                            j += 1;
                        }
                        if j == histogram.len() {
                            continue;
                        }
                        let denom = if j == 0 { histogram[0] } else { histogram[j] - histogram[j - 1] };
                        let rand_x1 = if j == 0 { rand as f32 / histogram[0] } else { (rand as f32 - histogram[j]) / denom.max(1e-6) };
                        let rand_y1 = qmc::halton(1, qmc_i);
                        let rand_x2 = qmc::halton(2, qmc_i);
                        let rand_y2 = qmc::halton(3, qmc_i);
                        let mut pt = crate::math::Point3::default();
                        let mut dir = Vector3::default();
                        let mut power = Color::BLACK;
                        lights[j].get_photon(rand_x1 as f64, rand_y1, rand_x2, rand_y2, &mut pt, &mut dir, &mut power);
                        power.scale(1.0 / num_emitted as f32);
                        let mut ray = crate::core::Ray::from_point_dir(&pt, &dir);
                        scene_arc.trace(&mut ray, &mut istate);
                        if istate.hit() {
                            let map_ref: &mut dyn PhotonStore = local_map.as_mut();
                            let _ = LightServer::shade_photon_hit_arc(&server_arc, &scene_arc, ray, &istate, map_ref, &power, qmc_i);
                        }
                    }

                    if local_done > 0 {
                        let now = counter.fetch_add(local_done, Ordering::Relaxed) + local_done;
                        let prev = last_ui.load(Ordering::Relaxed);
                        if now.saturating_sub(prev) >= ui_step {
                            if last_ui.compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
                                UI::task_update(now);
                            }
                        }
                    }
                });
            }
        });

        if UI::task_canceled() || canceled.load(Ordering::SeqCst) {
            UI::task_stop();
            return false;
        }

        photon_timer.end();
        UI::task_stop();
        UI::print_info(Module::LIGHT, format!("Tracing time for {} photons: {}", kind, photon_timer));

        // Merge per-thread stores back into the main map.
        for tm in thread_maps.iter() {
            if let Ok(guard) = tm.lock() {
                map.merge_from(guard.as_ref());
            }
        }
        true
    }

    pub fn get_radiance(
        &self,
        scene: &Scene,
        rx: f32,
        ry: f32,
        time: f32,
        i: i32,
        d: i32,
        mut ray: crate::core::Ray,
        istate: &mut IntersectionState,
        cache: Option<&mut crate::core::ShadingCache>,
    ) -> Option<ShadingState> {
        self.stats.eye_rays.fetch_add(1, Ordering::Relaxed);
        self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
        istate.set_time(time);

        #[cfg(feature = "phase_timing")]
        let t0 = std::time::Instant::now();
        scene.trace(&mut ray, istate);
        #[cfg(feature = "phase_timing")]
        crate::core::profile::record(crate::core::profile::Phase::EyeTrace, t0.elapsed());
        if istate.hit() {
            let mut state = ShadingState::from_intersection_mut(istate, istate.instance_ptr(), ray);
            state.set_raster(rx, ry);
            // Single-thread / legacy path: avoid allocating/cloning `Arc` per ray.
            // Safety: pointers remain valid for the duration of this call chain.
            state.set_scene_ptr(Some(scene as *const Scene));
            state.set_light_server_ptr(Some(self as *const LightServer));
            // Avoid cloning the GI engine Arc per ray; we only need a pointer.
            state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
            state.set_qmc(i, d);
            self.shade_hit(state, cache)
        } else {
            None
        }
    }

    /// Arc-based variant of `get_radiance()` which avoids cloning the full `Scene` and `LightServer`
    /// per ray. Multi-threaded renderers should prefer this.
    pub fn get_radiance_arc(
        server: &Arc<LightServer>,
        scene: &Arc<Scene>,
        rx: f32,
        ry: f32,
        time: f32,
        i: i32,
        d: i32,
        mut ray: crate::core::Ray,
        istate: &mut IntersectionState,
        cache: Option<&mut crate::core::ShadingCache>,
    ) -> Option<ShadingState> {
        server.stats.eye_rays.fetch_add(1, Ordering::Relaxed);
        server.stats.total_rays.fetch_add(1, Ordering::Relaxed);
        istate.set_time(time);

        let probe_match = Self::probe_matches(scene, rx, ry);
        if probe_match {
            let cam_x = rx.floor() as i32;
            let cam_y = ry.floor() as i32;
            let img_y = scene.image_height() - 1 - cam_y;
            UI::print_info(
                Module::SCENE,
                format!(
                    "PROBE pre-trace img=({},{}) cam=({},{}) rx={:.6} ry={:.6} t=[{:.9},{:.9}] o=({:.9},{:.9},{:.9}) d=({:.9},{:.9},{:.9}) time={:.6}",
                    cam_x,
                    img_y,
                    cam_x,
                    cam_y,
                    rx,
                    ry,
                    ray.get_min(),
                    ray.get_max(),
                    ray.ox,
                    ray.oy,
                    ray.oz,
                    ray.dx,
                    ray.dy,
                    ray.dz,
                    time
                ),
            );
        }

        #[cfg(feature = "phase_timing")]
        let _p = crate::core::profile::scope(crate::core::profile::Phase::EyeTrace);

        let _probe_guard = if probe_match {
            Some(crate::core::probe::TraceProbeGuard::activate())
        } else {
            None
        };
        scene.trace(&mut ray, istate);

        if probe_match {
            UI::print_info(
                Module::SCENE,
                format!(
                    "PROBE post-trace hit={} id={} t=[{:.9},{:.9}] inst={:p}",
                    istate.hit(),
                    istate.id,
                    ray.get_min(),
                    ray.get_max(),
                    istate.instance_ptr(),
                ),
            );
        }
        #[cfg(feature = "phase_timing")]
        drop(_p);

        if probe_match {
            UI::print_info(
                Module::SCENE,
                format!(
                    "PROBE post-trace hit={} id={} u={:.9} v={:.9} w={:.9} ray.max={:.9}",
                    istate.hit(),
                    istate.id,
                    istate.u,
                    istate.v,
                    istate.w,
                    ray.get_max()
                ),
            );
        }
        if istate.hit() {
            let mut state = ShadingState::from_intersection_mut(istate, istate.instance_ptr(), ray);
            state.set_raster(rx, ry);
            // Hot path: avoid per-hit `Arc::clone()`.
            state.set_scene_ptr(Some(Arc::as_ptr(scene)));
            state.set_light_server_ptr(Some(Arc::as_ptr(server)));
            // Avoid cloning the GI engine Arc per hit; pointer is enough.
            state.set_gi_engine_ptr(server.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
            state.set_qmc(i, d);
            let _shadow_probe = if probe_match && crate::core::probe::probe_shadow_enabled() {
                Some(crate::core::probe::ShadowProbeGuard::activate(64))
            } else {
                None
            };
            let out = server.shade_hit(state, cache);
            if probe_match {
                if let Some(s) = &out {
                    let (rx, ry) = s.raster_xy();
                    let cam_x = rx.floor() as i32;
                    let cam_y = ry.floor() as i32;
                    let img_y = scene.image_height() - 1 - cam_y;
                    let p = s.point().cloned().unwrap_or_default();
                    let n = s.normal().cloned().unwrap_or_default();
                    let ng = s.geo_normal().cloned().unwrap_or_default();
                    let uv = s.uv().cloned().unwrap_or_default();
                    let c = s.result();
                    UI::print_info(
                        Module::SCENE,
                        format!(
                            "PROBE shaded img=({},{}) cam=({},{}) behind={} p=({:.9},{:.9},{:.9}) n=({:.9},{:.9},{:.9}) ng=({:.9},{:.9},{:.9}) uv=({:.9},{:.9}) bias={:.9} result=({:.9},{:.9},{:.9})",
                            cam_x,
                            img_y,
                            cam_x,
                            cam_y,
                            s.is_behind(),
                            p.x,
                            p.y,
                            p.z,
                            n.x,
                            n.y,
                            n.z,
                            ng.x,
                            ng.y,
                            ng.z,
                            uv.x,
                            uv.y,
                            s.bias(),
                            c.r,
                            c.g,
                            c.b
                        ),
                    );
                }
            }
            out
        } else {
            None
        }
    }

    pub fn shade_hit(&self, mut state: ShadingState, mut cache: Option<&mut crate::core::ShadingCache>) -> Option<ShadingState> {
        // Extremely hot path: avoid `Arc` clones when possible.
        let inst_ptr = state.instance_ptr();
        if !inst_ptr.is_null() {
            // Safety: `instance_ptr` originates from the scene's owned instance list.
            unsafe { (&*inst_ptr).prepare_shading_state(&mut state) };
        }
        // Avoid cloning the GI engine Arc per shade; pointer is enough.
        state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));

        // Cache-enabled shading requires owning an `Arc` to pass around while mutating `state`.
        if cache.is_some() {
            let shader = if let Some(override_shader) = &self.shader_override {
                Some(override_shader.clone())
            } else {
                state.shader().cloned()
            };

            if shader.is_none() {
                static LOGGED: OnceLock<()> = OnceLock::new();
                LOGGED.get_or_init(|| {
                    UI::print_warning(Module::LIGHT, format!(
                        "shade_hit: missing shader id={} depths diff/refl/refr={}/{}/{}",
                        state.primitive_id(),
                        state.diffuse_depth(),
                        state.reflection_depth(),
                        state.refraction_depth()
                    ));
                });
            }

            if let Some(s) = shader.clone() {
                if let Some(cache_ref) = cache.as_mut() {
                    if let Some(c) = cache_ref.lookup(&state, &s) {
                        state.set_result(c);
                        Self::check_nan_inf(&state.result());
                        return Some(state);
                    }
                }
                #[cfg(feature = "phase_timing")]
                let _p = crate::core::profile::scope(crate::core::profile::Phase::Shade);
                let c = s.get_radiance(&mut state);
                #[cfg(feature = "phase_timing")]
                drop(_p);
                state.set_result(c);
                if let Some(cache) = cache.as_mut() {
                    cache.add(&state, &s, state.result());
                }
                Self::check_nan_inf(&state.result());
            } else {
                state.set_result(Color::BLACK);
            }
            return Some(state);
        }

        // No-cache path: use raw pointers to avoid `Arc` clones.
        let shader_ptr = if let Some(override_shader) = &self.shader_override {
            Some(Arc::as_ptr(override_shader))
        } else {
            state.shader().map(Arc::as_ptr)
        };

        if shader_ptr.is_none() {
            static LOGGED: OnceLock<()> = OnceLock::new();
            LOGGED.get_or_init(|| {
                UI::print_warning(Module::LIGHT, format!(
                    "shade_hit: missing shader id={} depths diff/refl/refr={}/{}/{}",
                    state.primitive_id(),
                    state.diffuse_depth(),
                    state.reflection_depth(),
                    state.refraction_depth()
                ));
            });
        }

        if let Some(shader_ptr) = shader_ptr {
            #[cfg(feature = "phase_timing")]
            let _p = crate::core::profile::scope(crate::core::profile::Phase::Shade);
            // Safety: pointer originates from an `Arc` owned by `self` or stored inside `state`.
            // It is used only within this scope while those owners are alive.
            let c = unsafe { (&*shader_ptr).get_radiance(&mut state) };
            #[cfg(feature = "phase_timing")]
            drop(_p);
            state.set_result(c);
            Self::check_nan_inf(&state.result());
        } else {
            state.set_result(Color::BLACK);
        }

        Some(state)
    }

    pub fn shade_hit_color(&self, state: ShadingState) -> Color {
        let c = self.shade_hit(state, None).map(|s| s.result()).unwrap_or(Color::BLACK);
        Self::check_nan_inf(&c);
        c
    }

    pub fn shade_bake_result(&self, mut state: ShadingState) -> Option<ShadingState> {
        let inst_ptr = state.instance_ptr();
        if !inst_ptr.is_null() {
            // Safety: pointer originates from the scene's owned instance list.
            unsafe { (&*inst_ptr).prepare_shading_state(&mut state) };
        }
        let shader = if let Some(override_shader) = &self.shader_override {
            Some(override_shader.clone())
        } else {
            state.shader().cloned()
        };
        if let Some(s) = shader {
            let c = s.get_radiance(&mut state);
            state.set_result(c);
        } else {
            state.set_result(Color::BLACK);
        }
        Self::check_nan_inf(&state.result());
        Some(state)
    }

    fn shade_photon_hit_arc(
        server: &Arc<LightServer>,
        scene: &Arc<Scene>,
        ray: crate::core::Ray,
        istate: &IntersectionState,
        map: &mut dyn PhotonStore,
        power: &Color,
        qmc_i: i32,
    ) -> Option<ShadingState> {
        if !istate.hit() {
            return None;
        }
        let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
        // Hot path: avoid per-photon `Arc::clone()`/`Arc` allocations.
        state.set_scene_ptr(Some(Arc::as_ptr(scene)));
        state.set_light_server_ptr(Some(Arc::as_ptr(server)));
        state.set_gi_engine_ptr(server.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
        state.set_qmc(qmc_i, 4);
        let map_ptr: *mut dyn PhotonStore = unsafe { std::mem::transmute::<&mut dyn PhotonStore, *mut dyn PhotonStore>(map) };
        state.set_photon_map(map_ptr);
        let inst_ptr = state.instance_ptr();
        if !inst_ptr.is_null() {
            // Safety: pointer originates from the scene's owned instance list.
            unsafe { (&*inst_ptr).prepare_shading_state(&mut state) };
        }
        let shader = if server.shader_override_photons {
            server.shader_override.clone()
        } else {
            state.shader().cloned()
        };
        if let Some(s) = shader {
            s.scatter_photon(&mut state, power);
        }
        Some(state)
    }

    pub fn trace_reflection(&self, scene: &Scene, previous: &ShadingState, mut ray: crate::core::Ray, i: i32) -> Color {
        if previous.reflection_depth() >= self.max_reflection_depth || previous.diffuse_depth() > 0 {
            return Color::BLACK;
        }
        if let Some(c) = previous
            .with_istate_mut(|istate| {
                istate.num_reflection_rays += 1;
                self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
                istate.set_time(previous.time());
                istate.reset_hit_fields();
                #[cfg(feature = "phase_timing")]
                let _p = crate::core::profile::scope(crate::core::profile::Phase::ReflectionTrace);
                scene.trace(&mut ray, istate);
                #[cfg(feature = "phase_timing")]
                drop(_p);
                self.stats.reflection_rays.fetch_add(1, Ordering::Relaxed);
                if istate.hit() {
                    let mut state = ShadingState::from_intersection_mut(istate, istate.instance_ptr(), ray);
                    state.set_scene_ptr(previous.scene_ptr());
                    state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                    state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                    state.set_raster(previous.raster_x(), previous.raster_y());
                    state.set_include_lights(previous.include_lights());
                    state.set_include_specular(previous.include_specular());
                    state.set_diffuse_depth(previous.diffuse_depth());
                    state.set_reflection_depth(previous.reflection_depth() + 1);
                    state.set_refraction_depth(previous.refraction_depth());
                    state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                    self.shade_hit(state, None).map(|s| s.result()).unwrap_or(Color::BLACK)
                } else {
                    Color::BLACK
                }
            })
        {
            return c;
        }

        Self::with_pooled_istate(|istate| {
            istate.num_reflection_rays += 1;
            self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
            #[cfg(feature = "phase_timing")]
            let _p = crate::core::profile::scope(crate::core::profile::Phase::ReflectionTrace);
            scene.trace(&mut ray, istate);
            #[cfg(feature = "phase_timing")]
            drop(_p);
            self.stats.reflection_rays.fetch_add(1, Ordering::Relaxed);
            if istate.hit() {
                let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_raster(previous.raster_x(), previous.raster_y());
                state.set_include_lights(previous.include_lights());
                state.set_include_specular(previous.include_specular());
                state.set_diffuse_depth(previous.diffuse_depth());
                state.set_reflection_depth(previous.reflection_depth() + 1);
                state.set_refraction_depth(previous.refraction_depth());
                state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                self.shade_hit(state, None).map(|s| s.result()).unwrap_or(Color::BLACK)
            } else {
                Color::BLACK
            }
        })
    }

    pub fn trace_glossy(&self, scene: &Scene, previous: &ShadingState, mut ray: crate::core::Ray, i: i32) -> Color {
        if previous.reflection_depth() >= self.max_reflection_depth || previous.diffuse_depth() > 0 {
            return Color::BLACK;
        }
        if let Some(c) = previous
            .with_istate_mut(|istate| {
                istate.num_glossy_rays += 1;
                self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
                istate.set_time(previous.time());
                istate.reset_hit_fields();
                #[cfg(feature = "phase_timing")]
                let _p = crate::core::profile::scope(crate::core::profile::Phase::GlossyTrace);
                scene.trace(&mut ray, istate);
                #[cfg(feature = "phase_timing")]
                drop(_p);
                self.stats.glossy_rays.fetch_add(1, Ordering::Relaxed);
                if istate.hit() {
                    let mut state = ShadingState::from_intersection_mut(istate, istate.instance_ptr(), ray);
                    state.set_scene_ptr(previous.scene_ptr());
                    state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                    state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                    state.set_raster(previous.raster_x(), previous.raster_y());
                    state.set_include_lights(false);
                    state.set_include_specular(false);
                    state.set_diffuse_depth(previous.diffuse_depth());
                    state.set_reflection_depth(previous.reflection_depth() + 1);
                    state.set_refraction_depth(previous.refraction_depth());
                    state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                    self.shade_hit_color(state)
                } else {
                    Color::BLACK
                }
            })
        {
            return c;
        }

        Self::with_pooled_istate(|istate| {
            istate.num_glossy_rays += 1;
            self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
            #[cfg(feature = "phase_timing")]
            let _p = crate::core::profile::scope(crate::core::profile::Phase::GlossyTrace);
            scene.trace(&mut ray, istate);
            #[cfg(feature = "phase_timing")]
            drop(_p);
            self.stats.glossy_rays.fetch_add(1, Ordering::Relaxed);
            if istate.hit() {
                let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_raster(previous.raster_x(), previous.raster_y());
                state.set_include_lights(false);
                state.set_include_specular(false);
                state.set_diffuse_depth(previous.diffuse_depth());
                state.set_reflection_depth(previous.reflection_depth() + 1);
                state.set_refraction_depth(previous.refraction_depth());
                state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                self.shade_hit_color(state)
            } else {
                Color::BLACK
            }
        })
    }

    pub fn trace_diffuse_photon(&self, scene: &Scene, previous: &ShadingState, mut ray: crate::core::Ray, power: &Color, map_ptr: *mut dyn PhotonStore) {
        if previous.diffuse_depth() >= self.max_diffuse_depth {
            return;
        }
        let allow = unsafe { (*map_ptr).allow_diffuse_bounced() };
        if !allow {
            return;
        }
        Self::with_pooled_istate(|istate| {
            scene.trace(&mut ray, istate);
            if istate.hit() {
                let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_photon_map(map_ptr);
                state.set_raster(previous.raster_x(), previous.raster_y());
                state.set_include_lights(previous.include_lights());
                state.set_include_specular(previous.include_specular());
                state.set_bias_value(previous.bias());
                state.set_diffuse_depth(previous.diffuse_depth() + 1);
                state.set_reflection_depth(previous.reflection_depth());
                state.set_refraction_depth(previous.refraction_depth());
                state.set_qmc(previous.qmc_i(), previous.qmc_d() + 2);
                let inst_ptr = state.instance_ptr();
                if !inst_ptr.is_null() {
                    // Safety: pointer originates from the scene's owned instance list.
                    unsafe { (&*inst_ptr).prepare_shading_state(&mut state) };
                }
                let shader = if self.shader_override_photons {
                    self.shader_override.clone()
                } else {
                    state.shader().cloned()
                };
                if let Some(s) = shader {
                    s.scatter_photon(&mut state, power);
                }
            }
        });
    }

    pub fn trace_reflection_photon(&self, scene: &Scene, previous: &ShadingState, mut ray: crate::core::Ray, power: &Color, map_ptr: *mut dyn PhotonStore) {
        if previous.reflection_depth() >= self.max_reflection_depth {
            return;
        }
        let allow = unsafe { (*map_ptr).allow_reflection_bounced() };
        if !allow {
            return;
        }
        Self::with_pooled_istate(|istate| {
            scene.trace(&mut ray, istate);
            if istate.hit() {
                let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_photon_map(map_ptr);
                state.set_raster(previous.raster_x(), previous.raster_y());
                state.set_include_lights(previous.include_lights());
                state.set_include_specular(previous.include_specular());
                state.set_bias_value(previous.bias());
                state.set_diffuse_depth(previous.diffuse_depth());
                state.set_reflection_depth(previous.reflection_depth() + 1);
                state.set_refraction_depth(previous.refraction_depth());
                state.set_qmc(previous.qmc_i(), previous.qmc_d() + 2);
                let inst_ptr = state.instance_ptr();
                if !inst_ptr.is_null() {
                    // Safety: pointer originates from the scene's owned instance list.
                    unsafe { (&*inst_ptr).prepare_shading_state(&mut state) };
                }
                let shader = if self.shader_override_photons {
                    self.shader_override.clone()
                } else {
                    state.shader().cloned()
                };
                if let Some(s) = shader {
                    s.scatter_photon(&mut state, power);
                }
            }
        });
    }

    pub fn trace_refraction_photon(&self, scene: &Scene, previous: &ShadingState, mut ray: crate::core::Ray, power: &Color, map_ptr: *mut dyn PhotonStore) {
        if previous.refraction_depth() >= self.max_refraction_depth {
            return;
        }
        let allow = unsafe { (*map_ptr).allow_refraction_bounced() };
        if !allow {
            return;
        }
        if let Some(n) = previous.geo_normal() {
            ray.ox -= 0.002 * n.x;
            ray.oy -= 0.002 * n.y;
            ray.oz -= 0.002 * n.z;
        }
        Self::with_pooled_istate(|istate| {
            scene.trace(&mut ray, istate);
            if istate.hit() {
                let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_photon_map(map_ptr);
                state.set_raster(previous.raster_x(), previous.raster_y());
                state.set_include_lights(previous.include_lights());
                state.set_include_specular(previous.include_specular());
                state.set_bias_value(previous.bias());
                state.set_diffuse_depth(previous.diffuse_depth());
                state.set_reflection_depth(previous.reflection_depth());
                state.set_refraction_depth(previous.refraction_depth() + 1);
                state.set_qmc(previous.qmc_i(), previous.qmc_d() + 2);
                let inst_ptr = state.instance_ptr();
                if !inst_ptr.is_null() {
                    // Safety: pointer originates from the scene's owned instance list.
                    unsafe { (&*inst_ptr).prepare_shading_state(&mut state) };
                }
                let shader = if self.shader_override_photons {
                    self.shader_override.clone()
                } else {
                    state.shader().cloned()
                };
                if let Some(s) = shader {
                    s.scatter_photon(&mut state, power);
                }
            }
        });
    }

    pub fn trace_refraction(&self, scene: &Scene, previous: &ShadingState, mut ray: crate::core::Ray, i: i32) -> Color {
        if previous.refraction_depth() >= self.max_refraction_depth || previous.diffuse_depth() > 0 {
            return Color::BLACK;
        }
        if let Some(c) = previous
            .with_istate_mut(|istate| {
                istate.num_refraction_rays += 1;
                self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
                istate.set_time(previous.time());
                istate.reset_hit_fields();
                #[cfg(feature = "phase_timing")]
                let _p = crate::core::profile::scope(crate::core::profile::Phase::RefractionTrace);
                scene.trace(&mut ray, istate);
                #[cfg(feature = "phase_timing")]
                drop(_p);
                self.stats.refraction_rays.fetch_add(1, Ordering::Relaxed);
                if istate.hit() {
                    let mut state = ShadingState::from_intersection_mut(istate, istate.instance_ptr(), ray);
                    state.set_scene_ptr(previous.scene_ptr());
                    state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                    state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                    state.set_raster(previous.raster_x(), previous.raster_y());
                    state.set_include_lights(previous.include_lights());
                    state.set_include_specular(previous.include_specular());
                    state.set_diffuse_depth(previous.diffuse_depth());
                    state.set_reflection_depth(previous.reflection_depth());
                    state.set_refraction_depth(previous.refraction_depth() + 1);
                    state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                    self.shade_hit(state, None).map(|s| s.result()).unwrap_or(Color::BLACK)
                } else {
                    Color::BLACK
                }
            })
        {
            return c;
        }

        Self::with_pooled_istate(|istate| {
            istate.num_refraction_rays += 1;
            self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
            #[cfg(feature = "phase_timing")]
            let _p = crate::core::profile::scope(crate::core::profile::Phase::RefractionTrace);
            scene.trace(&mut ray, istate);
            #[cfg(feature = "phase_timing")]
            drop(_p);
            self.stats.refraction_rays.fetch_add(1, Ordering::Relaxed);
            if istate.hit() {
                let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_raster(previous.raster_x(), previous.raster_y());
                state.set_include_lights(previous.include_lights());
                state.set_include_specular(previous.include_specular());
                state.set_diffuse_depth(previous.diffuse_depth());
                state.set_reflection_depth(previous.reflection_depth());
                state.set_refraction_depth(previous.refraction_depth() + 1);
                state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                self.shade_hit(state, None).map(|s| s.result()).unwrap_or(Color::BLACK)
            } else {
                Color::BLACK
            }
        })
    }

    pub fn trace_shadow(&self, scene: &Scene, mut ray: crate::core::Ray, istate: &mut IntersectionState) -> Color {
        self.stats.shadow_rays.fetch_add(1, Ordering::Relaxed);
        self.stats.total_rays.fetch_add(1, Ordering::Relaxed);

        #[cfg(feature = "phase_timing")]
        let _p = crate::core::profile::scope(crate::core::profile::Phase::ShadowTrace);
        let c = scene.trace_shadow(&mut ray, istate);
        #[cfg(feature = "phase_timing")]
        drop(_p);
        c
    }

    pub fn trace_final_gather(&self, scene: &Scene, previous: &ShadingState, mut ray: crate::core::Ray, i: i32) -> Option<ShadingState> {
        if previous.diffuse_depth() >= self.max_diffuse_depth {
            return None;
        }
        if let Some(res) = previous.with_istate_mut(|istate| {
            self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
            istate.set_time(previous.time());
            istate.reset_hit_fields();
            #[cfg(feature = "phase_timing")]
            let _p = crate::core::profile::scope(crate::core::profile::Phase::GIFinalGatherTrace);
            scene.trace(&mut ray, istate);
            #[cfg(feature = "phase_timing")]
            drop(_p);
            if istate.hit() {
                #[cfg(feature = "phase_timing")]
                let _pb = crate::core::profile::scope(crate::core::profile::Phase::GIFinalGatherStateBuild);
                let mut state = ShadingState::from_intersection_mut(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_raster(previous.raster_x(), previous.raster_y());
                state.set_include_lights(false);
                state.set_include_specular(false);
                state.set_bias_value(previous.bias());
                state.set_diffuse_depth(previous.diffuse_depth() + 1);
                state.set_reflection_depth(previous.reflection_depth());
                state.set_refraction_depth(previous.refraction_depth());
                state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                #[cfg(feature = "phase_timing")]
                drop(_pb);
                Some(state)
            } else {
                None
            }
        }) {
            return res;
        }

        Self::with_pooled_istate(|istate| {
            self.stats.total_rays.fetch_add(1, Ordering::Relaxed);
            #[cfg(feature = "phase_timing")]
            let _p = crate::core::profile::scope(crate::core::profile::Phase::GIFinalGatherTrace);
            scene.trace(&mut ray, istate);
            #[cfg(feature = "phase_timing")]
            drop(_p);
            if istate.hit() {
                #[cfg(feature = "phase_timing")]
                let _pb = crate::core::profile::scope(crate::core::profile::Phase::GIFinalGatherStateBuild);
                let mut state = ShadingState::from_intersection(istate, istate.instance_ptr(), ray);
                state.set_scene_ptr(previous.scene_ptr());
                state.set_light_server_ptr(previous.light_server_ptr().or(Some(self as *const _)));
                state.set_gi_engine_ptr(self.gi_engine.as_ref().map(|a| Arc::as_ptr(a)));
                state.set_raster(previous.raster_x(), previous.raster_y());
                // Match Java's ShadingState.createFinalGatherState(): final-gather hits disable
                // direct light sampling and specular bounces, but still allow diffuse GI
                // recursion (bounded by max diffuse depth).
                state.set_include_lights(false);
                state.set_include_specular(false);
                state.set_bias_value(previous.bias());
                state.set_diffuse_depth(previous.diffuse_depth() + 1);
                state.set_reflection_depth(previous.reflection_depth());
                state.set_refraction_depth(previous.refraction_depth());
                state.set_qmc(previous.qmc_i() + i, previous.qmc_d() + 2);
                #[cfg(feature = "phase_timing")]
                drop(_pb);
                Some(state)
            } else {
                None
            }
        })
    }

    pub fn get_global_radiance(&self, state: &ShadingState) -> Color {
        if let Some(gi) = &self.gi_engine {
            gi.get_global_radiance(state)
        } else {
            Color::BLACK
        }
    }

    pub fn get_irradiance(&self, state: &ShadingState, diffuse_reflectance: &Color) -> Color {
        if state.diffuse_depth() >= self.max_diffuse_depth {
            return Color::BLACK;
        }
        if let Some(gi) = &self.gi_engine {
            #[cfg(feature = "phase_timing")]
            let _p = crate::core::profile::scope(crate::core::profile::Phase::GIEngine);
            let c = gi.get_irradiance(state, diffuse_reflectance);
            #[cfg(feature = "phase_timing")]
            drop(_p);
            c
        } else {
            Color::BLACK
        }
    }

    pub fn init_light_samples(&self, state: &mut ShadingState) {
        for l in &self.lights {
            l.get_samples(state);
        }
    }

    pub fn init_caustic_samples(&self, state: &mut ShadingState) {
        if let Some(map) = &self.caustic_photon_map {
            map.get_samples(state);
        }
    }

    pub fn max_diffuse_depth(&self) -> i32 {
        self.max_diffuse_depth
    }

    pub fn max_reflection_depth(&self) -> i32 {
        self.max_reflection_depth
    }

    pub fn max_refraction_depth(&self) -> i32 {
        self.max_refraction_depth
    }

    fn check_nan_inf(c: &Color) {
        if c.is_nan() {
            UI::print_warning(Module::LIGHT, "NaN shading sample".to_string());
        } else if c.is_inf() {
            UI::print_warning(Module::LIGHT, "Inf shading sample".to_string());
        }
    }
}
