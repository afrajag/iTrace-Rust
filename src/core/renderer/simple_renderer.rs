use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

use crate::core::{Display, ImageSampler, IntersectionState, Options, Scene, ShadingState};
use crate::image::Color;
use crate::math::MathUtils;
use crate::system::{Module, Timer, UI};

/// Straightforward bucket renderer mirroring the original SimpleRenderer.
pub struct SimpleRenderer {
    scene: Option<Scene>,
    image_width: i32,
    image_height: i32,
    num_buckets_x: i32,
    num_buckets_y: i32,
    num_buckets: i32,
}

impl Default for SimpleRenderer {
    fn default() -> Self {
        Self {
            scene: None,
            image_width: 0,
            image_height: 0,
            num_buckets_x: 0,
            num_buckets_y: 0,
            num_buckets: 0,
        }
    }
}

impl ImageSampler for SimpleRenderer {
    fn prepare(&mut self, _options: &Options, scene: &Scene, w: i32, h: i32) -> bool {
        self.scene = Some(scene.clone());
        self.image_width = w;
        self.image_height = h;
        self.num_buckets_x = (self.image_width + 31) >> 5;
        self.num_buckets_y = (self.image_height + 31) >> 5;
        self.num_buckets = self.num_buckets_x * self.num_buckets_y;
        true
    }

    fn render(&mut self, display: &mut dyn Display) {
        let scene = match self.scene.clone() {
            Some(s) => Arc::new(s),
            None => return,
        };

        display.image_begin(self.image_width, self.image_height, 32);
        let bucket_counter = Arc::new(AtomicI32::new(0));
        let (tx, rx) = mpsc::channel();
        let threads = scene.threads();
        let bucket_size = 32;
        let num_buckets = self.num_buckets;
        let num_buckets_x = self.num_buckets_x;
        let width = self.image_width;
        let height = self.image_height;

        for thread_id in 0..threads {
            let scene = scene.clone();
            let tx = tx.clone();
            let bucket_counter = bucket_counter.clone();
            thread::spawn(move || {
                let mut istate = IntersectionState::new();
                loop {
                    let idx = bucket_counter.fetch_add(1, Ordering::SeqCst);
                    if idx >= num_buckets {
                        break;
                    }
                    let by = idx / num_buckets_x;
                    let bx = idx % num_buckets_x;
                    let x0 = bx * bucket_size;
                    let y0 = by * bucket_size;
                    let bw = MathUtils::clamp_i(bucket_size, 0, width - x0);
                    let bh = MathUtils::clamp_i(bucket_size, 0, height - y0);

                    // Match Java: prepare bucket before rendering, use threadID for border color.
                    let _ = tx.send(RenderMessage::Prepare { x0, y0, bw, bh, thread_id: thread_id as i32 });

                    let mut bucket_rgb = vec![Color::BLACK; (bw * bh) as usize];
                    let mut bucket_alpha = vec![0.0f32; (bw * bh) as usize];
                    for y in 0..bh {
                        for x in 0..bw {
                            let idx = (y * bw + x) as usize;
                            let pixel_x = x0 + x;
                            let pixel_y = height - 1 - (y0 + y);
                            let state: Option<ShadingState> =
                                Scene::get_radiance_arc(&scene, &mut istate, pixel_x as f32, pixel_y as f32, 0.0, 0.0, 0.0, 0, 0, None);
                            if let Some(s) = state {
                                bucket_rgb[idx] = s.result();
                                bucket_alpha[idx] = 1.0;
                            }
                        }
                    }
                    let _ = tx.send(RenderMessage::Bucket { x0, y0, bw, bh, rgb: bucket_rgb, alpha: bucket_alpha, istate, idx });
                    istate = IntersectionState::new();
                }
            });
        }
        drop(tx);

        let mut timer = Timer::default();
        timer.start();
        for msg in rx {
            match msg {
                RenderMessage::Prepare { x0, y0, bw, bh, thread_id } => {
                    display.image_prepare(x0, y0, bw, bh, thread_id);
                }
                RenderMessage::Bucket { x0, y0, bw, bh, rgb, alpha, istate, idx: _idx } => {
                    display.image_update(x0, y0, bw, bh, &rgb, &alpha);
                    scene.accumulate_stats(&istate);
                }
            }
        }
        timer.end();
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
        istate: IntersectionState,
        idx: i32,
    },
}
