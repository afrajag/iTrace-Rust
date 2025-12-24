use std::cmp::Ordering as CmpOrdering;
use std::collections::BinaryHeap;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

use crate::core::{Display, ImageSampler, IntersectionState, Options, Scene, ShadingState};
use crate::image::Color;
use crate::math::qmc;
use crate::system::{Module, Timer, UI};

#[derive(Clone, Default)]
struct SmallBucket {
    x: i32,
    y: i32,
    size: i32,
    contrast: f32,
}

impl PartialEq for SmallBucket {
    fn eq(&self, other: &Self) -> bool {
        self.contrast == other.contrast
    }
}
impl Eq for SmallBucket {}
impl PartialOrd for SmallBucket {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.contrast.partial_cmp(&other.contrast).unwrap_or(CmpOrdering::Equal).reverse())
    }
}
impl Ord for SmallBucket {
    fn cmp(&self, other: &Self) -> CmpOrdering {
        self.partial_cmp(other).unwrap_or(CmpOrdering::Equal)
    }
}

pub struct ProgressiveRenderer {
    scene: Option<Scene>,
    image_width: i32,
    image_height: i32,
}

impl Default for ProgressiveRenderer {
    fn default() -> Self {
        Self {
            scene: None,
            image_width: 640,
            image_height: 480,
        }
    }
}

impl ImageSampler for ProgressiveRenderer {
    fn prepare(&mut self, _options: &Options, scene: &Scene, w: i32, h: i32) -> bool {
        self.scene = Some(scene.clone());
        self.image_width = w;
        self.image_height = h;
        true
    }

    fn render(&mut self, display: &mut dyn Display) {
        let scene = match self.scene.clone() {
            Some(s) => Arc::new(s),
            None => return,
        };
        display.image_begin(self.image_width, self.image_height, 0);

        let mut root = SmallBucket { x: 0, y: 0, size: 1, contrast: 0.0 };
        while root.size < self.image_width.max(self.image_height) {
            root.size <<= 1;
        }
        let queue = Arc::new(Mutex::new({
            let mut q = BinaryHeap::new();
            q.push(root);
            q
        }));
        UI::task_start("Progressive Render", 0, (self.image_width * self.image_height) as i32);

        let (tx, rx) = mpsc::channel();
        let threads = scene.threads();
        for _ in 0..threads {
            let scene = scene.clone();
            let tx = tx.clone();
            let queue = queue.clone();
            let width = self.image_width;
            let height = self.image_height;
            thread::spawn(move || {
                let mut istate = IntersectionState::new();
                loop {
                    if UI::task_canceled() {
                        break;
                    }
                    let first = {
                        let mut lock = queue.lock().unwrap();
                        lock.pop()
                    };
                    let Some(first) = first else { break; };
                    progressive_render_next(&scene, width, height, &mut istate, first, &queue, &tx);
                }
                let _ = tx.send(RenderMessage::Stats(istate));
            });
        }
        drop(tx);

        let mut counter = 0;
        let mut timer = Timer::default();
        timer.start();
        for msg in rx {
            match msg {
                RenderMessage::Tile { x, y, w, h, color, alpha } => {
                    display.image_fill(x, y, w, h, color, alpha);
                    counter += w * h;
                    UI::task_update(counter);
                    if UI::task_canceled() {
                        break;
                    }
                }
                RenderMessage::Stats(istate) => scene.accumulate_stats(&istate),
            }
        }
        timer.end();
        UI::task_stop();
        UI::print_info(Module::IPR, format!("Rendering time: {}", timer));
        display.image_end();
    }
}

enum RenderMessage {
    Tile { x: i32, y: i32, w: i32, h: i32, color: Color, alpha: f32 },
    Stats(IntersectionState),
}

fn progressive_render_next(
    scene: &Arc<Scene>,
    width: i32,
    height: i32,
    istate: &mut IntersectionState,
    first: SmallBucket,
    queue: &Arc<Mutex<BinaryHeap<SmallBucket>>>,
    tx: &mpsc::Sender<RenderMessage>,
) {
    const TASK_SIZE: i32 = 16;
    let ds = first.size / TASK_SIZE;
    let mut use_mask = false;
    let mask = if let Ok(lock) = queue.lock() {
        use_mask = !lock.is_empty();
        2 * first.size / TASK_SIZE - 1
    } else {
        0
    };
    for i in 0..TASK_SIZE {
        let y = first.y + i * ds;
        if y >= height {
            break;
        }
        for j in 0..TASK_SIZE {
            let x = first.x + j * ds;
            if x >= width {
                break;
            }
            if use_mask && (x & mask) == 0 && (y & mask) == 0 {
                continue;
            }
            let instance = ((x & ((1 << qmc::MAX_SIGMA_ORDER) - 1)) << qmc::MAX_SIGMA_ORDER)
                + qmc::sigma(y & ((1 << qmc::MAX_SIGMA_ORDER) - 1), qmc::MAX_SIGMA_ORDER);
            let time = qmc::halton(1, instance);
            let lens_u = qmc::halton(2, instance);
            let lens_v = qmc::halton(3, instance);
            let state: Option<ShadingState> =
                Scene::get_radiance_arc(scene, istate, x as f32, height as f32 - 1.0 - y as f32, lens_u, lens_v, time, instance, 4, None);
            let c = state.as_ref().map(|s| s.result()).unwrap_or(Color::BLACK);
            let alpha = if state.is_some() { 1.0 } else { 0.0 };
            let _ = tx.send(RenderMessage::Tile {
                x,
                y,
                w: std::cmp::min(ds, width - x),
                h: std::cmp::min(ds, height - y),
                color: c,
                alpha,
            });
        }
    }
    if first.size >= 2 * TASK_SIZE {
        let size = first.size >> 1;
        let mut lock = queue.lock().unwrap();
        for dy in 0..2 {
            for dx in 0..2 {
                let nx = first.x + dx * size;
                let ny = first.y + dy * size;
                if nx < width && ny < height {
                    lock.push(SmallBucket { x: nx, y: ny, size, contrast: 1.0 / size as f32 });
                }
            }
        }
    }
}
