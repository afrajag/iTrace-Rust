use std::sync::{mpsc, Arc};
use std::thread;

use crate::core::bucket::BucketOrder;
use crate::core::{Display, ImageSampler, IntersectionState, Options, Scene, ShadingCache, ShadingState};
use crate::image::Color;
use crate::math::{qmc, MathUtils};
use crate::plugin_registry::PluginRegistry;
use crate::system::{Module, Timer, UI};
use std::sync::atomic::{AtomicI32, Ordering};

pub struct MultipassRenderer {
    scene: Option<Scene>,
    image_width: i32,
    image_height: i32,
    bucket_order_name: String,
    bucket_order: Option<Box<dyn BucketOrder>>,
    bucket_size: i32,
    bucket_counter: i32,
    bucket_coords: Vec<(i32, i32)>,
    num_samples: i32,
    inv_num_samples: f32,
    shading_cache: bool,
    cache_dir_tolerance: f32,
    cache_normal_tolerance: f32,
}

impl Default for MultipassRenderer {
    fn default() -> Self {
        Self {
            scene: None,
            image_width: 0,
            image_height: 0,
            bucket_order_name: "hilbert".to_string(),
            bucket_order: None,
            bucket_size: 32,
            bucket_counter: 0,
            bucket_coords: Vec::new(),
            num_samples: 16,
            inv_num_samples: 1.0 / 16.0,
            shading_cache: false,
            cache_dir_tolerance: 1e-5,
            cache_normal_tolerance: 1e-4,
        }
    }
}

impl ImageSampler for MultipassRenderer {
    fn prepare(&mut self, options: &Options, scene: &Scene, w: i32, h: i32) -> bool {
        self.scene = Some(scene.clone());
        self.image_width = w;
        self.image_height = h;

        let mut opts = options.clone();
        self.bucket_size = MathUtils::clamp_i(opts.get_int("bucket.size", self.bucket_size), 16, 512);
        self.bucket_order_name = opts.get_string("bucket.order", Some(self.bucket_order_name.clone())).unwrap_or_else(|| "hilbert".to_string());
        self.num_samples = opts.get_int("aa.samples", self.num_samples).max(1);
        self.inv_num_samples = 1.0 / self.num_samples as f32;
        self.shading_cache = opts.get_bool("aa.cache", self.shading_cache);
        self.cache_dir_tolerance = opts.get_float("aa.cacheDirTolerance", self.cache_dir_tolerance);
        self.cache_normal_tolerance = opts.get_float("aa.cacheNormalTolerance", self.cache_normal_tolerance);

        let num_buckets_x = (self.image_width + self.bucket_size - 1) / self.bucket_size;
        let num_buckets_y = (self.image_height + self.bucket_size - 1) / self.bucket_size;
        self.bucket_order = PluginRegistry::create_bucket_order(&self.bucket_order_name);
        self.bucket_coords = self
            .bucket_order
            .as_ref()
            .map(|o| o.get_bucket_sequence(num_buckets_x, num_buckets_y, &opts))
            .unwrap_or_default();

        UI::print_info(Module::BCKT, format!("Multipass renderer settings:"));
        UI::print_info(Module::BCKT, format!("  * Resolution:         {}x{}", self.image_width, self.image_height));
        UI::print_info(Module::BCKT, format!("  * Bucket size:        {}", self.bucket_size));
        UI::print_info(Module::BCKT, format!("  * Number of buckets:  {}x{}", num_buckets_x, num_buckets_y));
        UI::print_info(Module::BCKT, format!("  * Samples / pixel:    {}", self.num_samples));
        UI::print_info(Module::BCKT, format!("  * Shading cache:      {}", if self.shading_cache { "enabled" } else { "disabled" }));
        true
    }

    fn render(&mut self, display: &mut dyn Display) {
        let scene = match self.scene.clone() {
            Some(s) => Arc::new(s),
            None => return,
        };
        display.image_begin(self.image_width, self.image_height, self.bucket_size);
        self.bucket_counter = 0;
        let mut timer = Timer::default();
        timer.start();
        UI::task_start("Rendering", 0, (self.bucket_coords.len()) as i32);

        let threads = scene.threads();
        let (tx, rx) = mpsc::channel();
        let counter = Arc::new(AtomicI32::new(0));
        for thread_id in 0..threads {
            let scene = scene.clone();
            let tx = tx.clone();
            let coords = self.bucket_coords.clone();
            let bucket_size = self.bucket_size;
            let num_samples = self.num_samples;
            let inv_num_samples = self.inv_num_samples;
            let shading_cache = self.shading_cache;
            let cache_dir_tolerance = self.cache_dir_tolerance;
            let cache_normal_tolerance = self.cache_normal_tolerance;
            let width = self.image_width;
            let height = self.image_height;
            let counter = counter.clone();
            let thread_id = thread_id as i32;
            thread::spawn(move || {
                let mut istate = IntersectionState::new();
                let mut cache = shading_cache.then(|| ShadingCache::new(cache_dir_tolerance, cache_normal_tolerance));
                loop {
                    let index = counter.fetch_add(1, Ordering::SeqCst) as usize;
                    if index >= coords.len() {
                        break;
                    }
                    let (bx, by) = coords[index];
                    if UI::task_canceled() {
                        break;
                    }
                    let x0 = bx * bucket_size;
                    let y0 = by * bucket_size;
                    let bw = MathUtils::clamp_i(bucket_size, 0, width - x0);
                    let bh = MathUtils::clamp_i(bucket_size, 0, height - y0);

                    // Match Java: prepare bucket before rendering, use threadID for border color.
                    let _ = tx.send(RenderMessage::Prepare {
                        x0,
                        y0,
                        bw,
                        bh,
                        thread_id,
                    });

                    let mut bucket_rgb = vec![Color::BLACK; (bw * bh) as usize];
                    let mut bucket_alpha = vec![0.0f32; (bw * bh) as usize];
                    for y in 0..bh {
                        let cy = height - 1 - (y0 + y);
                        for x in 0..bw {
                            let cx = x0 + x;
                            let mut c = Color::BLACK;
                            let mut a = 0.0;
                            let instance = ((cx & ((1 << qmc::MAX_SIGMA_ORDER) - 1)) << qmc::MAX_SIGMA_ORDER)
                                + qmc::sigma(cy & ((1 << qmc::MAX_SIGMA_ORDER) - 1), qmc::MAX_SIGMA_ORDER);
                            let jitter_x = qmc::halton(0, instance);
                            let jitter_y = qmc::halton(1, instance);
                            let jitter_t = qmc::halton(2, instance);
                            let jitter_u = qmc::halton(3, instance);
                            let jitter_v = qmc::halton(4, instance);
                            for s in 0..num_samples {
                                let rx = cx as f32 + 0.5 + warp_cubic(qmc::mod1(jitter_x + s as f64 * inv_num_samples as f64)) as f32;
                                let ry = cy as f32 + 0.5 + warp_cubic(qmc::mod1(jitter_y + qmc::halton(0, s))) as f32;
                                let time = qmc::mod1(jitter_t + qmc::halton(1, s));
                                let lens_u = qmc::mod1(jitter_u + qmc::halton(2, s));
                                let lens_v = qmc::mod1(jitter_v + qmc::halton(3, s));
                                let state: Option<ShadingState> = Scene::get_radiance_arc(
                                    &scene,
                                    &mut istate,
                                    rx,
                                    ry,
                                    lens_u,
                                    lens_v,
                                    time,
                                    instance + s,
                                    5,
                                    cache.as_mut(),
                                );
                                if let Some(s) = state {
                                    c.add(&s.result());
                                    a += 1.0;
                                }
                            }
                            let idx = (y * bw + x) as usize;
                            let mut scaled = c;
                            scaled.scale(inv_num_samples);
                            bucket_rgb[idx] = scaled;
                            bucket_alpha[idx] = a * inv_num_samples;
                            if let Some(cache) = cache.as_mut() {
                                cache.reset();
                            }
                        }
                    }
                    let _ = tx.send(RenderMessage::Bucket {
                        x0,
                        y0,
                        bw,
                        bh,
                        rgb: bucket_rgb,
                        alpha: bucket_alpha,
                        thread_id,
                    });
                }
                let cache_stats = cache.as_ref().map(|c| (c.hits, c.misses, c.sum_depth, c.num_caches));
                let _ = tx.send(RenderMessage::Stats { istate, cache: cache_stats });
            });
        }
        drop(tx);

        for msg in rx {
            match msg {
                RenderMessage::Prepare { x0, y0, bw, bh, thread_id } => {
                    display.image_prepare(x0, y0, bw, bh, thread_id);
                }
                RenderMessage::Bucket { x0, y0, bw, bh, rgb, alpha, thread_id: _thread_id } => {
                    display.image_update(x0, y0, bw, bh, &rgb, &alpha);
                    self.bucket_counter += 1;
                    UI::task_update(self.bucket_counter);
                    if UI::task_canceled() {
                        break;
                    }
                }
                RenderMessage::Stats { istate, cache } => {
                    scene.accumulate_stats(&istate);
                    if let Some((hits, misses, sum_depth, num_caches)) = cache {
                        if let Ok(mut s) = scene.stats().lock() {
                            s.accumulate_cache(hits, misses, sum_depth, num_caches);
                        }
                    }
                }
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
        x0: i32,
        y0: i32,
        bw: i32,
        bh: i32,
        rgb: Vec<Color>,
        alpha: Vec<f32>,
        thread_id: i32,
    },
    Stats {
        istate: IntersectionState,
        cache: Option<(u64, u64, u64, u64)>,
    },
}

/// Cubic BSpline warping function from the Java implementation.
fn warp_cubic(x: f64) -> f64 {
    if x < (1.0 / 24.0) {
        qpow(24.0 * x) - 2.0
    } else if x < 0.5 {
        distb1((24.0 / 11.0) * (x - (1.0 / 24.0))) - 1.0
    } else if x < (23.0 / 24.0) {
        1.0 - distb1((24.0 / 11.0) * ((23.0 / 24.0) - x))
    } else {
        2.0 - qpow(24.0 * (1.0 - x))
    }
}

fn qpow(x: f64) -> f64 {
    x.sqrt().sqrt()
}

fn distb1(x: f64) -> f64 {
    let mut u = x;
    for _ in 0..5 {
        u = (11.0 * x + u * u * (6.0 + u * (8.0 - 9.0 * u))) / (4.0 + 12.0 * u * (1.0 + u * (1.0 - u)));
    }
    u
}
