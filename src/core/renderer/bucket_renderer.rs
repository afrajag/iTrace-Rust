use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(feature = "ray_timing")]
use std::sync::atomic::AtomicU64;
use crossbeam_channel;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::core::{BucketOrder, Display, Filter, ImageSampler, IntersectionState, Options, Scene, ShadingState};
use crate::core::{BucketParameter, ImageParameter};
use crate::image::Color;
use crate::math::{qmc, MathUtils};
use crate::plugin_registry::PluginRegistry;
use crate::system::{Module, UI};
use crate::system::Timer;

/// Bucket-based renderer with adaptive AA, bucket ordering, and filtering.
pub struct BucketRenderer {
    scene: Option<Arc<Scene>>,
    image_width: i32,
    image_height: i32,

    // Bucketing
    bucket_order_name: String,
    bucket_order: Option<Box<dyn BucketOrder>>,
    bucket_size: i32,
    buckets: Vec<(i32, i32)>,

    // Anti-aliasing
    min_aa_depth: i32,
    max_aa_depth: i32,
    super_sampling: i32,
    contrast_threshold: f32,
    jitter: bool,
    display_aa: bool,

    inv_super_sampling: f64,
    sub_pixel_size: i32,
    min_step_size: i32,
    max_step_size: i32,
    sigma_order: usize,
    sigma_length: i32,
    thresh: f32,
    use_jitter: bool,

    // Filtering
    filter_name: String,
    filter: Option<Box<dyn Filter>>,
    fs: i32,
    fhs: f32,

    dump_buckets: bool,
}

    // Per-ray timing diagnostics to spot expensive samples.
    // Per-ray timing diagnostics are very expensive under contention.
    // Keep them behind a feature flag so release renders scale properly.
    #[cfg(feature = "ray_timing")]
    static RAY_TIME_ACC_NS: AtomicU64 = AtomicU64::new(0);
    #[cfg(feature = "ray_timing")]
    static RAY_TIME_COUNT: AtomicU64 = AtomicU64::new(0);
    #[cfg(feature = "ray_timing")]
    static RAY_TIME_MAX_NS: AtomicU64 = AtomicU64::new(0);
    #[cfg(feature = "ray_timing")]
    static RAY_SLOW_LOGS: AtomicUsize = AtomicUsize::new(0);
    #[cfg(feature = "ray_timing")]
    const RAY_SLOW_LOG_LIMIT: usize = 64;
    #[cfg(feature = "ray_timing")]
    const RAY_SLOW_NS: u64 = 10_000_000; // 10 ms

impl Default for BucketRenderer {
    fn default() -> Self {
        Self {
            scene: None,
            image_width: 0,
            image_height: 0,
            bucket_order_name: BucketParameter::ORDER_HILBERT.to_string(),
            bucket_order: None,
            bucket_size: 32,
            buckets: Vec::new(),
            min_aa_depth: 0,
            max_aa_depth: 2,
            super_sampling: 1,
            contrast_threshold: 0.1,
            jitter: false,
            display_aa: false,
            inv_super_sampling: 1.0,
            sub_pixel_size: 1,
            min_step_size: 1,
            max_step_size: 1,
            sigma_order: 0,
            sigma_length: 0,
            thresh: 0.0,
            use_jitter: false,
            filter_name: "box".to_string(),
            filter: None,
            fs: 0,
            fhs: 0.0,
            dump_buckets: false,
        }
    }
}

impl BucketRenderer {
    fn clamp_and_setup_filter(&mut self) {
        self.fhs = self.filter.as_ref().map(|f| f.get_size() * 0.5).unwrap_or(0.5);
        self.fs = (self.sub_pixel_size as f32 * (self.fhs - 0.5)).ceil() as i32;
    }

    fn clamp_sampling(&mut self) {
        self.min_aa_depth = MathUtils::clamp_i(self.min_aa_depth, -4, 5);
        self.max_aa_depth = MathUtils::clamp_i(self.max_aa_depth, self.min_aa_depth, 5);
        self.super_sampling = MathUtils::clamp_i(self.super_sampling, 1, 256);
        self.inv_super_sampling = 1.0 / self.super_sampling as f64;
        self.sub_pixel_size = if self.max_aa_depth > 0 { 1 << self.max_aa_depth } else { 1 };
        self.min_step_size = if self.max_aa_depth >= 0 { 1 } else { 1 << (-self.max_aa_depth) };
        self.max_step_size = if self.min_aa_depth == self.max_aa_depth {
            self.min_step_size
        } else if self.min_aa_depth > 0 {
            1 << self.min_aa_depth
        } else {
            self.sub_pixel_size << (-self.min_aa_depth)
        };
        self.use_jitter = self.jitter && self.max_aa_depth > 0;
        self.contrast_threshold = MathUtils::clamp_f(self.contrast_threshold, 0.0, 1.0);
        self.thresh = self.contrast_threshold * (2.0f32).powi(self.min_aa_depth);
        self.sigma_order = usize::min(qmc::MAX_SIGMA_ORDER, (self.max_aa_depth.max(0) + 13) as usize);
        self.sigma_length = 1 << self.sigma_order;
    }

    fn aa_depth_to_string(depth: i32) -> String {
        let pixel_aa = if depth < 0 { -(1 << (-depth)) } else { 1 << depth };
        let samples = pixel_aa * pixel_aa;
        format!("{}{} sample{}", if depth < 0 { "1/" } else { "" }, samples, if depth == 0 { "" } else { "s" })
    }
}

impl ImageSampler for BucketRenderer {
    fn prepare(&mut self, options: &Options, scene: &Scene, width: i32, height: i32) -> bool {
        let mut opts = options.clone();
        self.scene = Some(Arc::new(scene.clone()));
        self.image_width = width;
        self.image_height = height;

        self.bucket_size = MathUtils::clamp_i(opts.get_int(BucketParameter::PARAM_BUCKET_SIZE, self.bucket_size), 16, 512);
        self.bucket_order_name = opts
            .get_string(BucketParameter::PARAM_BUCKET_ORDER, Some(self.bucket_order_name.clone()))
            .unwrap_or_else(|| BucketParameter::ORDER_HILBERT.to_string());

        self.min_aa_depth = opts.get_int(ImageParameter::PARAM_AA_MIN, self.min_aa_depth);
        self.max_aa_depth = opts.get_int(ImageParameter::PARAM_AA_MAX, self.max_aa_depth);
        self.super_sampling = opts.get_int(ImageParameter::PARAM_AA_SAMPLES, self.super_sampling);
        self.display_aa = opts.get_bool(ImageParameter::PARAM_AA_DISPLAY, self.display_aa);
        self.jitter = opts.get_bool(ImageParameter::PARAM_AA_JITTER, self.jitter);
        self.contrast_threshold = opts.get_float(ImageParameter::PARAM_AA_CONTRAST, self.contrast_threshold);

        self.clamp_sampling();

        let buckets_x = (width + self.bucket_size - 1) / self.bucket_size;
        let buckets_y = (height + self.bucket_size - 1) / self.bucket_size;
        self.bucket_order = PluginRegistry::create_bucket_order(&self.bucket_order_name)
            .or_else(|| {
                UI::print_warning(Module::BCKT, format!("Unrecognized bucket order '{}' - defaulting to hilbert", self.bucket_order_name));
                PluginRegistry::create_bucket_order(BucketParameter::ORDER_HILBERT)
            });
        if let Some(order) = self.bucket_order.as_ref() {
            self.buckets = order.get_bucket_sequence(buckets_x, buckets_y, &opts);
        } else {
            self.buckets.clear();
        }

        // Filter setup
        self.filter_name = opts.get_string(ImageParameter::PARAM_FILTER, Some(self.filter_name.clone())).unwrap_or_else(|| "box".to_string());
        self.filter = PluginRegistry::filter_plugins().lock().unwrap().create_object(&self.filter_name);
        if self.filter.is_none() {
            UI::print_warning(Module::BCKT, format!("Unrecognized filter type: '{}' - defaulting to box", self.filter_name));
            self.filter_name = "box".to_string();
            self.filter = PluginRegistry::filter_plugins().lock().unwrap().create_object(&self.filter_name);
        }
        self.clamp_and_setup_filter();

        UI::print_info(Module::BCKT, format!("Bucket renderer settings:"));
        UI::print_info(Module::BCKT, format!("  * Resolution:         {}x{}", self.image_width, self.image_height));
        UI::print_info(Module::BCKT, format!("  * Bucket size:        {}", self.bucket_size));
        UI::print_info(Module::BCKT, format!("  * Number of buckets:  {}x{}", buckets_x, buckets_y));
        if self.min_aa_depth != self.max_aa_depth {
            UI::print_info(Module::BCKT, format!(
                "  * Anti-aliasing:      {} -> {} (adaptive)",
                Self::aa_depth_to_string(self.min_aa_depth),
                Self::aa_depth_to_string(self.max_aa_depth),
            ));
        } else {
            UI::print_info(
                Module::BCKT,
                format!("  * Anti-aliasing:      {} (fixed)", Self::aa_depth_to_string(self.min_aa_depth)),
            );
        }
        UI::print_info(Module::BCKT, format!("  * Rays per sample:    {}", self.super_sampling));
        UI::print_info(Module::BCKT, format!("  * Subpixel jitter:    {}", if self.use_jitter { "on" } else if self.jitter { "auto-off" } else { "off" }));
        UI::print_info(Module::BCKT, format!("  * Contrast threshold: {:.2}", self.contrast_threshold));
        UI::print_info(Module::BCKT, format!("  * Filter type:        {}", self.filter_name));
        UI::print_info(Module::BCKT, format!("  * Filter size:        {:.2} pixels", self.fhs * 2.0));
        true
    }

    fn render(&mut self, display: &mut dyn Display) {
        let scene = match &self.scene {
            Some(s) => s.clone(),
            None => {
                UI::print_error(Module::BCKT, "BucketRenderer used before prepare");
                return;
            }
        };

        display.image_begin(self.image_width, self.image_height, self.bucket_size);
        let buckets = Arc::new(self.buckets.clone());
        let bucket_count = buckets.len();
        let counter = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = crossbeam_channel::unbounded::<RenderMessage>();

        let thread_count = scene.threads();
            if !UI::java_log_style() {
                UI::print_info(Module::BCKT, format!("Threads: {}", thread_count));
            }
        let scene_root = scene.clone();
        let mut handles = Vec::with_capacity(thread_count);
        UI::task_start("Rendering", 0, bucket_count as i32);
        let mut timer = Timer::default();
        timer.start();

        for thread_id in 0..thread_count {
            let buckets = buckets.clone();
            let counter = counter.clone();
            let tx = tx.clone();
            let scene = scene_root.clone();
            let filter_name = self.filter_name.clone();
            let image_width = self.image_width;
            let image_height = self.image_height;
            let bucket_size = self.bucket_size;
            let sub_pixel_size = self.sub_pixel_size;
            let min_step_size = self.min_step_size;
            let max_step_size = self.max_step_size;
            let fs = self.fs;
            let fhs = self.fhs;
            let sigma_order = self.sigma_order;
            let sigma_length = self.sigma_length;
            let use_jitter = self.use_jitter;
            let super_sampling = self.super_sampling;
            let inv_super_sampling = self.inv_super_sampling;
            let thresh = self.thresh;
            let display_aa = self.display_aa;
            let dump_buckets = self.dump_buckets;

            let thread_id_i32 = thread_id as i32;

            let handle = thread::spawn(move || {
                let mut istate = IntersectionState::new();
                let mut scratch = BucketScratch::default();
                let mut filter = PluginRegistry::filter_plugins().lock().unwrap().create_object(&filter_name)
                    .or_else(|| PluginRegistry::filter_plugins().lock().unwrap().create_object("box"));
                let filter = filter.take();

                while let Some(idx) = {
                    let i = counter.fetch_add(1, Ordering::Relaxed);
                    if i >= bucket_count { None } else { Some(i) }
                } {
                    if UI::task_canceled() {
                        break;
                    }
                    let (bx, by) = buckets[idx];
                    if let Some(ref filter) = filter {
                        // Match Java: prepare bucket *before* rendering and use threadID for the border color.
                        let x0 = bx * bucket_size;
                        let y0 = by * bucket_size;
                        let bw = std::cmp::min(bucket_size, image_width - x0);
                        let bh = std::cmp::min(bucket_size, image_height - y0);
                        let _ = tx.send(RenderMessage::Prepare {
                            x0,
                            y0,
                            bw,
                            bh,
                            thread_id: thread_id_i32,
                        });

                        let start = Instant::now();
                        let rays_before = istate.num_rays;
                        let result = render_bucket(
                            &scene,
                            filter.as_ref(),
                            bx,
                            by,
                            bucket_size,
                            image_width,
                            image_height,
                            sub_pixel_size,
                            min_step_size,
                            max_step_size,
                            fs,
                            fhs,
                            sigma_order,
                            sigma_length,
                            use_jitter,
                            super_sampling,
                            inv_super_sampling,
                            thresh,
                            display_aa,
                            dump_buckets,
                            &mut istate,
                            &mut scratch,
                        );
                        let elapsed = start.elapsed();
                        let rays_after = istate.num_rays;
                        let ray_delta = rays_after.saturating_sub(rays_before);
                        if elapsed > Duration::from_secs(5) {
                            UI::print_detailed(Module::BCKT, format!("Bucket ({}, {}) took {:.2?} ({} rays)", bx, by, elapsed, ray_delta));
                        } else if ray_delta > 10_000_000 {
                            UI::print_detailed(Module::BCKT, format!("Bucket ({}, {}) traced {} rays", bx, by, ray_delta));
                        }
                        let _ = tx.send(RenderMessage::Bucket {
                            index: idx as i32,
                            thread_id: thread_id_i32,
                            bucket: result,
                        });
                    }
                }
                scene.accumulate_stats(&istate);
            });
            handles.push(handle);
            // Align with Java's low priority toggle
            if scene_root.low_priority() {
                thread::sleep(Duration::from_millis(1));
            }
        }

        drop(tx);
        let mut _received = 0;
        while let Ok(msg) = rx.recv() {
            match msg {
                RenderMessage::Prepare { x0, y0, bw, bh, thread_id } => {
                    display.image_prepare(x0, y0, bw, bh, thread_id);
                }
                RenderMessage::Bucket { index, thread_id: _thread_id, bucket } => {
                    // Do not call image_prepare here; Java calls it before rendering.
                    display.image_update(bucket.x0, bucket.y0, bucket.bw, bucket.bh, &bucket.colors, &bucket.alpha);
                    UI::task_update(index);
                    _received += 1;
                }
            }
        }

        // Report traversal cost for diagnostics if available.
        let total_visits = crate::core::primitive::sphere_flake::VISIT_ACC.swap(0, std::sync::atomic::Ordering::Relaxed);
        let total_visit_rays = crate::core::primitive::sphere_flake::VISIT_RAYS.swap(0, std::sync::atomic::Ordering::Relaxed);
        if total_visit_rays > 0 {
            let avg = total_visits as f64 / total_visit_rays as f64;
            UI::print_info(Module::GEOM, format!("Sphereflake visits: {} rays, avg {:.0} nodes/ray", total_visit_rays, avg));
        }

        // Report per-ray timing diagnostics.
        #[cfg(feature = "ray_timing")]
        {
            let t_ns = RAY_TIME_ACC_NS.swap(0, Ordering::Relaxed);
            let t_count = RAY_TIME_COUNT.swap(0, Ordering::Relaxed);
            let t_max = RAY_TIME_MAX_NS.swap(0, Ordering::Relaxed);
            if t_count > 0 {
                let avg_ns = t_ns as f64 / t_count as f64;
                UI::print_detailed(Module::BCKT, format!(
                    "Ray timing: {} rays, avg {:.1} us, max {:.1} ms",
                    t_count,
                    avg_ns / 1_000.0,
                    t_max as f64 / 1_000_000.0,
                ));
            }
        }

        for (i, handle) in handles.into_iter().enumerate() {
            if let Err(_) = handle.join() {
                UI::print_error(Module::BCKT, format!("Bucket processing thread {} of {} was interrupted", i + 1, thread_count));
            }
        }

        timer.end();
        UI::task_stop();
        UI::print_info(Module::BCKT, format!("Render time: {}", timer));
        display.image_end();
    }
}

enum RenderMessage {
    Prepare {
        x0: i32,
        y0: i32,
        bw: i32,
        bh: i32,
        thread_id: i32,
    },
    Bucket {
        index: i32,
        thread_id: i32,
        bucket: BucketResult,
    },
}

struct BucketResult {
    x0: i32,
    y0: i32,
    bw: i32,
    bh: i32,
    colors: Vec<Color>,
    alpha: Vec<f32>,
}

#[derive(Default)]
struct BucketScratch {
    samples: Vec<ImageSample>,
}

#[derive(Copy, Clone)]
struct ImageSample {
    rx: f32,
    ry: f32,
    i: i32,
    n: i32,
    c: Option<Color>,
    alpha: f32,
    instance_ptr: usize,
    shader_ptr: usize,
    nx: f32,
    ny: f32,
    nz: f32,
}

impl ImageSample {
    fn new(rx: f32, ry: f32, i: i32) -> Self {
        Self {
            rx,
            ry,
            i,
            n: 0,
            c: None,
            alpha: 0.0,
            instance_ptr: 0,
            shader_ptr: 0,
            nx: 1.0,
            ny: 1.0,
            nz: 1.0,
        }
    }

    fn set(&mut self, state: Option<&ShadingState>) {
        match state {
            Some(s) => {
                self.c = Some(s.result());
                self.shader_ptr = s
                    .shader()
                    .map(|sh| Arc::as_ptr(sh) as *const () as usize)
                    .unwrap_or(0);
                self.instance_ptr = s.instance_ptr() as usize;
                if let Some(n) = s.normal() {
                    self.nx = n.x;
                    self.ny = n.y;
                    self.nz = n.z;
                }
                self.alpha = if s.instance().is_some() { 1.0 } else { 0.0 };
            }
            None => {
                self.c = Some(Color::BLACK);
                self.alpha = 0.0;
                self.shader_ptr = 0;
                self.instance_ptr = 0;
            }
        }
        self.n = 1;
    }

    fn add(&mut self, state: Option<&ShadingState>) {
        if self.n == 0 {
            self.c = Some(Color::BLACK);
        }
        if let Some(s) = state {
            if let Some(mut c) = self.c {
                c.add(&s.result());
                self.c = Some(c);
            } else {
                self.c = Some(s.result());
            }
            self.alpha += if s.instance().is_some() { 1.0 } else { 0.0 };
            // Important: match Java behavior.
            // When a pixel sample is supersampled (aa.samples > 1), Java only accumulates
            // radiance/alpha and does NOT update instance/shader/normal metadata.
            // That metadata is used for adaptive-AA edge detection and is only meaningful
            // for un-averaged (single-sample) pixels.
        }
        self.n += 1;
    }

    fn scale(&mut self, s: f32) {
        if let Some(mut c) = self.c {
            c.scale(s);
            self.c = Some(c);
        }
        self.alpha *= s;
    }

    fn processed(&self) -> bool {
        self.c.is_some()
    }

    fn sampled(&self) -> bool {
        self.n > 0
    }

    fn is_different(&self, other: &ImageSample, thresh: f32) -> bool {
        if self.instance_ptr != other.instance_ptr {
            return true;
        }
        if self.shader_ptr != other.shader_ptr {
            return true;
        }
        match (self.c, other.c) {
            (Some(c1), Some(c2)) => {
                if Color::has_contrast(&c1, &c2, thresh) {
                    return true;
                }
            }
            _ => return true,
        }
        let denom = self.alpha + other.alpha;
        if denom > 1.0e-6 {
            if ((self.alpha - other.alpha).abs() / denom) > thresh {
                return true;
            }
        }
        let dot = self.nx * other.nx + self.ny * other.ny + self.nz * other.nz;
        dot < 0.9
    }

    fn bilerp(result: &mut ImageSample, i00: &ImageSample, i01: &ImageSample, i10: &ImageSample, i11: &ImageSample, dx: f32, dy: f32) {
        let k00 = (1.0 - dx) * (1.0 - dy);
        let k01 = (1.0 - dx) * dy;
        let k10 = dx * (1.0 - dy);
        let k11 = dx * dy;
        if let (Some(c00), Some(c01), Some(c10), Some(c11)) = (i00.c, i01.c, i10.c, i11.c) {
            let mut c = Color::BLACK;
            c.madd(k00, &c00);
            c.madd(k01, &c01);
            c.madd(k10, &c10);
            c.madd(k11, &c11);
            result.c = Some(c);
        }
        result.alpha = k00 * i00.alpha + k01 * i01.alpha + k10 * i10.alpha + k11 * i11.alpha;
        // Important: match Java behavior.
        // Interpolated samples are considered "processed" (have a color) but NOT "sampled".
        // This allows them to be recomputed later if they become corner samples for
        // neighboring refinement blocks, ensuring consistent adaptive AA decisions.
    }
}

fn compute_sub_pixel(
    sample: &mut ImageSample,
    scene: &Arc<Scene>,
    super_sampling: i32,
    inv_super_sampling: f64,
    istate: &mut IntersectionState,
) {
    let x = sample.rx;
    let y = sample.ry;
    let q0 = qmc::halton(1, sample.i);
    let q1 = qmc::halton(2, sample.i);
    let q2 = qmc::halton(3, sample.i);
    if super_sampling > 1 {
        #[cfg(feature = "ray_timing")]
        let start = Instant::now();
        #[cfg(feature = "phase_timing")]
        let _p0 = crate::core::profile::scope(crate::core::profile::Phase::AASample);
        let state0 = Scene::get_radiance_arc(scene, istate, x, y, q1, q2, q0, sample.i, 4, None);
        #[cfg(feature = "phase_timing")]
        drop(_p0);
        #[cfg(feature = "ray_timing")]
        record_ray_time(start.elapsed(), x, y);
        sample.add(state0.as_ref());
        for s in 1..super_sampling {
            let time = qmc::mod1(q0 + s as f64 * inv_super_sampling);
            let lens_u = qmc::mod1(q1 + qmc::halton(0, s));
            let lens_v = qmc::mod1(q2 + qmc::halton(1, s));
            #[cfg(feature = "ray_timing")]
            let start = Instant::now();
            #[cfg(feature = "phase_timing")]
            let _p0 = crate::core::profile::scope(crate::core::profile::Phase::AASample);
            let st = Scene::get_radiance_arc(scene, istate, x, y, lens_u, lens_v, time, sample.i + s, 4, None);
            #[cfg(feature = "phase_timing")]
            drop(_p0);
            #[cfg(feature = "ray_timing")]
            record_ray_time(start.elapsed(), x, y);
            sample.add(st.as_ref());
        }
        sample.scale(1.0 / super_sampling as f32);
    } else {
        #[cfg(feature = "ray_timing")]
        let start = Instant::now();
        #[cfg(feature = "phase_timing")]
        let _p0 = crate::core::profile::scope(crate::core::profile::Phase::AASample);
        let state0 = Scene::get_radiance_arc(scene, istate, x, y, q1, q2, q0, sample.i, 4, None);
        #[cfg(feature = "phase_timing")]
        drop(_p0);
        #[cfg(feature = "ray_timing")]
        record_ray_time(start.elapsed(), x, y);
        sample.set(state0.as_ref());
    }
}

fn refine_samples(
    samples: &mut [ImageSample],
    sbw: i32,
    x: i32,
    y: i32,
    step_size: i32,
    thresh: f32,
    min_step_size: i32,
    scene: &Arc<Scene>,
    super_sampling: i32,
    inv_super_sampling: f64,
    istate: &mut IntersectionState,
) {
    let dx = step_size;
    let dy = step_size * sbw;
    let i00 = (x + y * sbw) as usize;
    let i01 = (x + y * sbw + dy) as usize;
    let i10 = (x + dx + y * sbw) as usize;
    let i11 = (x + dx + y * sbw + dy) as usize;

    if !samples[i00].sampled() {
        compute_sub_pixel(&mut samples[i00], scene, super_sampling, inv_super_sampling, istate);
    }
    if !samples[i01].sampled() {
        compute_sub_pixel(&mut samples[i01], scene, super_sampling, inv_super_sampling, istate);
    }
    if !samples[i10].sampled() {
        compute_sub_pixel(&mut samples[i10], scene, super_sampling, inv_super_sampling, istate);
    }
    if !samples[i11].sampled() {
        compute_sub_pixel(&mut samples[i11], scene, super_sampling, inv_super_sampling, istate);
    }

    let s00 = samples[i00];
    let s01 = samples[i01];
    let s10 = samples[i10];
    let s11 = samples[i11];

    if step_size > min_step_size {
        if s00.is_different(&s01, thresh)
            || s00.is_different(&s10, thresh)
            || s00.is_different(&s11, thresh)
            || s01.is_different(&s11, thresh)
            || s10.is_different(&s11, thresh)
            || s01.is_different(&s10, thresh)
        {
            let step = step_size >> 1;
            let next_thresh = thresh * 2.0;
            refine_samples(samples, sbw, x, y, step, next_thresh, min_step_size, scene, super_sampling, inv_super_sampling, istate);
            refine_samples(samples, sbw, x + step, y, step, next_thresh, min_step_size, scene, super_sampling, inv_super_sampling, istate);
            refine_samples(samples, sbw, x, y + step, step, next_thresh, min_step_size, scene, super_sampling, inv_super_sampling, istate);
            refine_samples(samples, sbw, x + step, y + step, step, next_thresh, min_step_size, scene, super_sampling, inv_super_sampling, istate);
            return;
        }
    }

    let ds = 1.0 / step_size as f32;
    for i in 0..=step_size {
        for j in 0..=step_size {
            let idx = (x + i + (y + j) * sbw) as usize;
            if !samples[idx].processed() {
                ImageSample::bilerp(&mut samples[idx], &s00, &s01, &s10, &s11, i as f32 * ds, j as f32 * ds);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_bucket(
    scene: &Arc<Scene>,
    filter: &dyn Filter,
    bx: i32,
    by: i32,
    bucket_size: i32,
    image_width: i32,
    image_height: i32,
    sub_pixel_size: i32,
    min_step_size: i32,
    max_step_size: i32,
    fs: i32,
    fhs: f32,
    sigma_order: usize,
    sigma_length: i32,
    use_jitter: bool,
    super_sampling: i32,
    inv_super_sampling: f64,
    thresh: f32,
    display_aa: bool,
    dump_buckets: bool,
    istate: &mut IntersectionState,
    scratch: &mut BucketScratch,
) -> BucketResult {
    let probe_pixel = probe_pixel_from_env();

    let x0 = bx * bucket_size;
    let y0 = by * bucket_size;
    let bw = MathUtils::clamp_i(bucket_size, 0, image_width - x0);
    let bh = MathUtils::clamp_i(bucket_size, 0, image_height - y0);

    let sx0 = x0 * sub_pixel_size - fs;
    let sy0 = y0 * sub_pixel_size - fs;
    let mut sbw = bw * sub_pixel_size + fs * 2;
    let mut sbh = bh * sub_pixel_size + fs * 2;

    sbw = (sbw + (max_step_size - 1)) & (!(max_step_size - 1));
    sbh = (sbh + (max_step_size - 1)) & (!(max_step_size - 1));
    if max_step_size > 1 {
        sbw += 1;
        sbh += 1;
    }

    let needed = (sbw * sbh) as usize;
    scratch.samples.clear();
    if scratch.samples.capacity() < needed {
        scratch.samples.reserve(needed - scratch.samples.capacity());
    }
    let samples = &mut scratch.samples;
    let inv_sub_pixel_size = 1.0f32 / sub_pixel_size as f32;
    for y in 0..sbh {
        for x in 0..sbw {
            let sx = sx0 + x;
            let sy = sy0 + y;
            let j = sx & (sigma_length - 1);
            let k = sy & (sigma_length - 1);
            let i = (j << sigma_order) + qmc::sigma(k, sigma_order) as i32;
            let dx = if use_jitter { qmc::halton(0, k) as f32 } else { 0.5 };
            let dy = if use_jitter { qmc::halton(0, j) as f32 } else { 0.5 };
            let rx = (sx as f32 + dx) * inv_sub_pixel_size;
            let mut ry = (sy as f32 + dy) * inv_sub_pixel_size;
            ry = image_height as f32 - ry;
            samples.push(ImageSample::new(rx, ry, i));
        }
    }

    let mut x = 0;
    while x < sbw - 1 {
        let mut y = 0;
        while y < sbh - 1 {
            #[cfg(feature = "phase_timing")]
            let _p0 = crate::core::profile::scope(crate::core::profile::Phase::AARefine);
            refine_samples(
                samples,
                sbw,
                x,
                y,
                max_step_size,
                thresh,
                min_step_size,
                scene,
                super_sampling,
                inv_super_sampling,
                istate,
            );
            #[cfg(feature = "phase_timing")]
            drop(_p0);
            y += max_step_size;
        }
        x += max_step_size;
    }

    if dump_buckets {
        UI::print_info(Module::BCKT, format!("Dumping bucket [{}, {}]", bx, by));
    }

    let mut bucket_colors = vec![Color::BLACK; (bw * bh) as usize];
    let mut bucket_alpha = vec![0.0f32; (bw * bh) as usize];

    if display_aa {
        let inv_area = inv_sub_pixel_size * inv_sub_pixel_size;
        for y in 0..bh {
            for x in 0..bw {
                let mut sampled = 0;
                for i in 0..sub_pixel_size {
                    for j in 0..sub_pixel_size {
                        let sx = x * sub_pixel_size + fs + i;
                        let sy = y * sub_pixel_size + fs + j;
                        let s = (sx + sy * sbw) as usize;
                        if samples[s].sampled() {
                            sampled += 1;
                        }
                    }
                }
                let idx = (x + y * bw) as usize;
                bucket_colors[idx] = Color::gray(sampled as f32 * inv_area);
                bucket_alpha[idx] = 1.0;
            }
        }
    } else {
        let mut cy = image_height as f32 - (y0 as f32 + 0.5);
        for y in 0..bh {
            let mut cx = x0 as f32 + 0.5;
            for x in 0..bw {
                let mut c = Color::BLACK;
                let mut a = 0.0f32;
                let mut weight = 0.0f32;

                let is_probe = probe_pixel.is_some_and(|(px, py)| px == (x0 + x) && py == (y0 + y));
                if is_probe {
                    UI::print_info(
                        Module::SCENE,
                        format!(
                            "PROBE filter-start img=({},{}) cx={:.6} cy={:.6} fs={} fhs={:.6}",
                            x0 + x,
                            y0 + y,
                            cx,
                            cy,
                            fs,
                            fhs
                        ),
                    );
                }

                for j in -fs..=fs {
                    let sy = y * sub_pixel_size + j + fs;
                    if sy < 0 || sy >= sbh {
                        continue;
                    }
                    for i in -fs..=fs {
                        let sx = x * sub_pixel_size + i + fs;
                        if sx < 0 || sx >= sbw {
                            continue;
                        }
                        let s_idx = (sx + sy * sbw) as usize;
                        let dx = samples[s_idx].rx - cx;
                        if dx.abs() > fhs {
                            continue;
                        }
                        let dy = samples[s_idx].ry - cy;
                        if dy.abs() > fhs {
                            continue;
                        }
                        let f = filter.get(dx, dy);

                        if is_probe {
                            let sc = samples[s_idx].c.unwrap_or(Color::BLACK);
                            UI::print_info(
                                Module::SCENE,
                                format!(
                                    "PROBE filter-tap sx={} sy={} rx={:.9} ry={:.9} dx={:.9} dy={:.9} f={:.9} sampled={} a={:.9} c=({:.9},{:.9},{:.9})",
                                    sx,
                                    sy,
                                    samples[s_idx].rx,
                                    samples[s_idx].ry,
                                    dx,
                                    dy,
                                    f,
                                    samples[s_idx].sampled(),
                                    samples[s_idx].alpha,
                                    sc.r,
                                    sc.g,
                                    sc.b
                                ),
                            );
                        }

                        if let Some(sample_c) = samples[s_idx].c {
                            c.madd(f, &sample_c);
                        }
                        a += f * samples[s_idx].alpha;
                        weight += f;
                    }
                }
                let idx = (x + y * bw) as usize;
                if weight > 0.0 {
                    let inv_w = 1.0 / weight;
                    c.scale(inv_w);
                    a *= inv_w;
                    bucket_colors[idx] = c;
                    bucket_alpha[idx] = a;

                    if is_probe {
                        UI::print_info(
                            Module::SCENE,
                            format!(
                                "PROBE filter-end img=({},{}) weight={:.9} out_a={:.9} out_c=({:.9},{:.9},{:.9})",
                                x0 + x,
                                y0 + y,
                                weight,
                                a,
                                c.r,
                                c.g,
                                c.b
                            ),
                        );
                    }
                } else {
                    bucket_colors[idx] = Color::BLACK;
                    bucket_alpha[idx] = 0.0;

                    if is_probe {
                        UI::print_info(
                            Module::SCENE,
                            format!(
                                "PROBE filter-end img=({},{}) weight=0 out_a=0 out_c=(0,0,0)",
                                x0 + x,
                                y0 + y
                            ),
                        );
                    }
                }
                cx += 1.0;
            }
            cy -= 1.0;
        }
    }

    BucketResult { x0, y0, bw, bh, colors: bucket_colors, alpha: bucket_alpha }
}

fn probe_pixel_from_env() -> Option<(i32, i32)> {
    let s = std::env::var("ITRACE_PROBE_PIXEL").ok()?;
    let (xs, ys) = s.split_once(',')?;
    let x = xs.trim().parse::<i32>().ok()?;
    let y = ys.trim().parse::<i32>().ok()?;
    Some((x, y))
}

#[cfg(feature = "ray_timing")]
fn record_ray_time(elapsed: Duration, px: f32, py: f32) {
    let ns = elapsed.as_nanos() as u64;
    RAY_TIME_ACC_NS.fetch_add(ns, Ordering::Relaxed);
    RAY_TIME_COUNT.fetch_add(1, Ordering::Relaxed);
    let mut prev = RAY_TIME_MAX_NS.load(Ordering::Relaxed);
    while ns > prev {
        match RAY_TIME_MAX_NS.compare_exchange(prev, ns, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(actual) => prev = actual,
        }
    }

    if ns >= RAY_SLOW_NS {
        let logged = RAY_SLOW_LOGS.fetch_add(1, Ordering::Relaxed);
        if logged < RAY_SLOW_LOG_LIMIT {
            UI::print_detailed(Module::BCKT, format!("Slow ray {:.1} ms at pixel ({:.2}, {:.2})", ns as f64 / 1_000_000.0, px, py));
        }
    }
}

#[cfg(not(feature = "ray_timing"))]
#[inline(always)]
#[allow(dead_code)]
fn record_ray_time(_elapsed: Duration, _px: f32, _py: f32) {}
