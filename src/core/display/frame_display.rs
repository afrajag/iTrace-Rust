use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;

use image::{ImageBuffer, Rgba};

use crate::core::Display;
use crate::image::Color;

#[derive(Debug, Clone)]
pub enum FrameUserEvent {
    /// Request a redraw (used for imagePrepare/imageUpdate/imageEnd, and throttled imageFill).
    RequestRedraw,
    /// Notify the UI that a new image has begun (used to apply Java's initial sizing + optional fit).
    ImageBegin { width: i32, height: i32 },
    /// Notify the UI that rendering is complete (window stays open; this is informational).
    RenderFinished,
}

#[derive(Debug)]
struct State {
    img_w: usize,
    img_h: usize,
    /// Image pixels in RGBA byte order.
    img_rgba: Vec<u8>,

    // View transform matching Java ImagePanel
    xo: f32,
    yo: f32,
    w: f32,
    h: f32,

    repaint_counter: Instant,
    generation: u64,

    dull_previous_image: bool,

    // Optional save path (FrameDisplay(String filename) in Java)
    save_filename: Option<String>,
}

impl State {
    fn empty(dull_previous_image: bool, save_filename: Option<String>) -> Self {
        Self {
            img_w: 0,
            img_h: 0,
            img_rgba: Vec::new(),
            xo: 0.0,
            yo: 0.0,
            w: 0.0,
            h: 0.0,
            repaint_counter: Instant::now(),
            generation: 0,
            dull_previous_image,
            save_filename,
        }
    }

    fn idx(&self, x: usize, y: usize) -> usize {
        (y * self.img_w + x) * 4
    }

    fn dull_in_place(&mut self) {
        // Java: ((rgba & 0xFEFEFEFE) >>> 1) + ((rgba & 0xFCFCFCFC) >>> 2)
        // In Java the backing buffer is an opaque ARGB int; keep our alpha opaque
        // so the preview and PNG output never become accidentally transparent.
        for px in self.img_rgba.chunks_exact_mut(4) {
            for c in &mut px[0..3] {
                let v = *c;
                *c = (v >> 1).wrapping_add(v >> 2);
            }
            px[3] = 255;
        }
    }

    fn ensure_image(&mut self, w: usize, h: usize) {
        if self.img_w == w && self.img_h == h && !self.img_rgba.is_empty() {
            if self.dull_previous_image {
                self.dull_in_place();
            }
            return;
        }
        self.img_w = w;
        self.img_h = h;
        // Opaque black by default (matches Java FrameDisplay/BufferedImage).
        self.img_rgba = vec![0u8; w * h * 4];
        for a in self.img_rgba.chunks_exact_mut(4).map(|px| &mut px[3]) {
            *a = 255;
        }
        self.w = w as f32;
        self.h = h as f32;
        self.xo = 0.0;
        self.yo = 0.0;
    }

    fn set_pixel_rgba(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8, a: u8) {
        if x >= self.img_w || y >= self.img_h {
            return;
        }
        let idx = self.idx(x, y);
        self.img_rgba[idx] = r;
        self.img_rgba[idx + 1] = g;
        self.img_rgba[idx + 2] = b;
        self.img_rgba[idx + 3] = a;
    }
}

/// Java-compatible frame display: ports `FrameDisplay` + `ImagePanel` behavior.
///
/// This struct is the *render-thread* side: it updates a shared framebuffer and notifies the UI
/// via a `winit` EventLoopProxy.
#[derive(Debug, Clone)]
pub struct FrameDisplay {
    state: Arc<Mutex<State>>,
    tx: Sender<FrameUserEvent>,
}

impl FrameDisplay {
    pub fn new(tx: Sender<FrameUserEvent>, save_filename: Option<String>) -> Self {
        Self {
            state: Arc::new(Mutex::new(State::empty(false, save_filename))),
            tx,
        }
    }

    pub fn new_with_dull_previous_image(
        tx: Sender<FrameUserEvent>,
        dull_previous_image: bool,
        save_filename: Option<String>,
    ) -> Self {
        Self {
            state: Arc::new(Mutex::new(State::empty(dull_previous_image, save_filename))),
            tx,
        }
    }

    pub fn view_state(&self) -> FrameViewState {
        FrameViewState { inner: self.state.clone() }
    }

    fn send(&self, ev: FrameUserEvent) {
        // Ignore errors when UI has already exited.
        let _ = self.tx.send(ev);
    }
}

/// A UI-side handle exposing the ImagePanel view state and pixel buffer.
///
/// The UI loop uses this to implement pan/zoom/fit/reset and to render the current image.
#[derive(Debug)]
pub struct FrameViewState {
    inner: Arc<Mutex<State>>,
}

impl FrameViewState {
    pub fn snapshot(&self) -> FrameSnapshot {
        let guard = self.inner.lock().unwrap();
        FrameSnapshot {
            img_w: guard.img_w,
            img_h: guard.img_h,
            img_rgba: guard.img_rgba.clone(),
            xo: guard.xo,
            yo: guard.yo,
            w: guard.w,
            h: guard.h,
            generation: guard.generation,
        }
    }

    pub fn generation(&self) -> u64 {
        self.inner.lock().unwrap().generation
    }

    pub fn reset(&self) {
        let mut s = self.inner.lock().unwrap();
        s.xo = 0.0;
        s.yo = 0.0;
        if s.img_w > 0 && s.img_h > 0 {
            s.w = s.img_w as f32;
            s.h = s.img_h as f32;
        }
        s.generation = s.generation.wrapping_add(1);
    }

    pub fn fit(&self, win_w: f32, win_h: f32) {
        let mut s = self.inner.lock().unwrap();
        s.xo = 0.0;
        s.yo = 0.0;
        if s.img_w == 0 || s.img_h == 0 {
            return;
        }

        // Java:
        // float wx = Math.max(getWidth() - 10, 100);
        // float hx = wx * image.getHeight() / image.getWidth();
        // float hy = Math.max(getHeight() - 10, 100);
        // float wy = hy * image.getWidth() / image.getHeight();
        let wx = (win_w - 10.0).max(100.0);
        let hx = wx * (s.img_h as f32) / (s.img_w as f32);
        let hy = (win_h - 10.0).max(100.0);
        let wy = hy * (s.img_w as f32) / (s.img_h as f32);

        if hx > hy {
            s.w = wy;
            s.h = hy;
        } else {
            s.w = wx;
            s.h = hx;
        }
        s.generation = s.generation.wrapping_add(1);
    }

    pub fn drag(&self, dx: i32, dy: i32) {
        let mut s = self.inner.lock().unwrap();
        s.xo += dx as f32;
        s.yo += dy as f32;
        s.generation = s.generation.wrapping_add(1);
    }

    pub fn zoom(&self, dx: i32, dy: i32, win_w: f32, win_h: f32) {
        let mut s = self.inner.lock().unwrap();
        let mut a = dx.max(dy);
        let b = dx.min(dy);
        if b.abs() > a.abs() {
            a = b;
        }
        if a == 0 {
            return;
        }

        // window center
        let cx = win_w * 0.5;
        let cy = win_h * 0.5;

        // origin of the image in window space
        let x = s.xo + (win_w - s.w) * 0.5;
        let y = s.yo + (win_h - s.h) * 0.5;

        // coordinates of the pixel we are over (the center pixel)
        let mut sx = cx - x;
        let mut sy = cy - y;

        let new_w = s.w + a as f32;
        if new_w > 100.0 {
            s.h = new_w * s.h / s.w;
            sx = new_w * sx / s.w;
            sy = new_w * sy / s.w;
            s.w = new_w;
        }

        // restore center pixel
        let x2 = cx - sx;
        let y2 = cy - sy;

        s.xo = x2 - (win_w - s.w) * 0.5;
        s.yo = y2 - (win_h - s.h) * 0.5;
        s.generation = s.generation.wrapping_add(1);
    }

    pub fn save_filename(&self) -> Option<String> {
        self.inner.lock().unwrap().save_filename.clone()
    }
}

#[derive(Debug, Clone)]
pub struct FrameSnapshot {
    pub img_w: usize,
    pub img_h: usize,
    pub img_rgba: Vec<u8>,
    pub xo: f32,
    pub yo: f32,
    pub w: f32,
    pub h: f32,
    pub generation: u64,
}

impl Display for FrameDisplay {
    fn image_begin(&mut self, width: i32, height: i32, _bucket_size: i32) {
        let (w, h) = (width.max(1) as usize, height.max(1) as usize);
        {
            let mut s = self.state.lock().unwrap();
            s.ensure_image(w, h);
            s.repaint_counter = Instant::now();
            s.generation = s.generation.wrapping_add(1);
        }
        self.send(FrameUserEvent::ImageBegin { width, height });
        self.send(FrameUserEvent::RequestRedraw);
    }

    fn image_prepare(&mut self, x: i32, y: i32, width: i32, height: i32, id: i32) {
        // Java: BORDERS[id % BORDERS.length] | 0xFF000000
        const BORDERS: [(u8, u8, u8); 6] = [
            (255, 0, 0),
            (0, 255, 0),
            (0, 0, 255),
            (255, 255, 0),
            (0, 255, 255),
            (255, 0, 255),
        ];
        let (br, bg, bb) = BORDERS[(id.rem_euclid(BORDERS.len() as i32)) as usize];

        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let w = width.max(0) as usize;
        let h = height.max(0) as usize;

        let mut s = self.state.lock().unwrap();
        for by in 0..h {
            for bx in 0..w {
                if bx == 0 || bx + 1 == w {
                    if 5 * by < h || 5 * (h - by - 1) < h {
                        s.set_pixel_rgba(x0 + bx, y0 + by, br, bg, bb, 255);
                    }
                } else if by == 0 || by + 1 == h {
                    if 5 * bx < w || 5 * (w - bx - 1) < w {
                        s.set_pixel_rgba(x0 + bx, y0 + by, br, bg, bb, 255);
                    }
                }
            }
        }
        s.generation = s.generation.wrapping_add(1);
        drop(s);
        self.send(FrameUserEvent::RequestRedraw);
    }

    fn image_update(&mut self, x: i32, y: i32, width: i32, height: i32, data: &[Color], alpha: &[f32]) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let w = width.max(0) as usize;
        let h = height.max(0) as usize;

        let mut s = self.state.lock().unwrap();
        for j in 0..h {
            for i in 0..w {
                let idx = j * w + i;
                let a = alpha.get(idx).copied().unwrap_or(1.0);
                // Match Java FrameDisplay: always paint opaque pixels (alpha is an internal
                // accumulation weight, not UI transparency).
                let mut c = data[idx].copy();
                if a > 0.0 {
                    c.scale(1.0 / a);
                }
                c.to_non_linear();
                let packed = c.to_rgba_packed(1.0);
                let rr = ((packed >> 16) & 0xFF) as u8;
                let gg = ((packed >> 8) & 0xFF) as u8;
                let bb = (packed & 0xFF) as u8;
                s.set_pixel_rgba(x0 + i, y0 + j, rr, gg, bb, 255);
            }
        }
        s.generation = s.generation.wrapping_add(1);
        drop(s);
        self.send(FrameUserEvent::RequestRedraw);
    }

    fn image_fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color, alpha: f32) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let w = width.max(0) as usize;
        let h = height.max(0) as usize;

        // Match Java FrameDisplay: always fill opaque pixels.
        let mut c = color.copy();
        if alpha > 0.0 {
            c.scale(1.0 / alpha);
        }
        c.to_non_linear();
        let packed = c.to_rgba_packed(1.0);
        let rr = ((packed >> 16) & 0xFF) as u8;
        let gg = ((packed >> 8) & 0xFF) as u8;
        let bb = (packed & 0xFF) as u8;
        let aa = 255u8;

        let mut need_repaint = false;
        {
            let mut s = self.state.lock().unwrap();
            for j in 0..h {
                for i in 0..w {
                    s.set_pixel_rgba(x0 + i, y0 + j, rr, gg, bb, aa);
                }
            }
            let now = Instant::now();
            if s.repaint_counter + Duration::from_millis(125) < now {
                s.repaint_counter = now;
                need_repaint = true;
            }
            s.generation = s.generation.wrapping_add(1);
        }
        if need_repaint {
            self.send(FrameUserEvent::RequestRedraw);
        }
    }

    fn image_end(&mut self) {
        // Match Java FrameDisplay(String filename): save at end if requested.
        let (save_filename, w, h, rgba) = {
            let s = self.state.lock().unwrap();
            (s.save_filename.clone(), s.img_w, s.img_h, s.img_rgba.clone())
        };

        if let Some(filename) = save_filename {
            if w > 0 && h > 0 {
                if let Some(img) = ImageBuffer::<Rgba<u8>, _>::from_vec(w as u32, h as u32, rgba) {
                    let _ = img.save(filename);
                }
            }
        }

        self.send(FrameUserEvent::RequestRedraw);
        self.send(FrameUserEvent::RenderFinished);
    }
}
