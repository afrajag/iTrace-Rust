use std::env;
use std::path::Path;
use std::process;
use std::time::{Duration, Instant};

use itrace::itrace_api::ITraceAPI;
use itrace::core::{FrameDisplay, FrameSnapshot, FrameUserEvent, FrameViewState};
use itrace::system::{run_system_check, Module, UI};

use pixels::{Pixels, SurfaceTexture};
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Event, MouseButton, MouseScrollDelta, VirtualKeyCode, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::WindowBuilder;

fn print_usage() {
    eprintln!(
        "Usage: itrace-cli <scene.itr> [--output output.png] [--display frame] [--width W --height H] [--sampler bucket|fast|ipr] [--threads N] \
[--aa-min N --aa-max N --aa-samples N] [--aa-jitter] [--gi-samples N] [--gi-engine NAME] [--no-gi] [--accel NAME] [--exposure STOPS]"
    );
}

fn draw_preview(frame: &mut [u8], win_w: u32, win_h: u32, snap: &FrameSnapshot) {
    // Clear to black.
    for px in frame.chunks_exact_mut(4) {
        px[0] = 0;
        px[1] = 0;
        px[2] = 0;
        px[3] = 255;
    }

    if snap.img_w == 0 || snap.img_h == 0 {
        return;
    }

    let win_wf = win_w as f32;
    let win_hf = win_h as f32;
    let x = (snap.xo + (win_wf - snap.w) * 0.5).round() as i32;
    let y = (snap.yo + (win_hf - snap.h) * 0.5).round() as i32;
    let iw = snap.w.round() as i32;
    let ih = snap.h.round() as i32;

    // White border (matches Java ImagePanel).
    let x0 = x - 1;
    let y0 = y - 1;
    let x1 = x + iw + 1;
    let y1 = y + ih + 1;

    let mut put = |px: i32, py: i32, r: u8, g: u8, b: u8| {
        if px < 0 || py < 0 {
            return;
        }
        let (px, py) = (px as u32, py as u32);
        if px >= win_w || py >= win_h {
            return;
        }
        let idx = ((py * win_w + px) * 4) as usize;
        frame[idx] = r;
        frame[idx + 1] = g;
        frame[idx + 2] = b;
        frame[idx + 3] = 255;
    };

    // Top and bottom
    for px in x0..=x1 {
        put(px, y0, 255, 255, 255);
        put(px, y1, 255, 255, 255);
    }
    // Left and right
    for py in y0..=y1 {
        put(x0, py, 255, 255, 255);
        put(x1, py, 255, 255, 255);
    }

    if iw <= 0 || ih <= 0 {
        return;
    }

    // Draw scaled image over black background (alpha blended onto black).
    for dy in 0..ih {
        let dst_y = y + dy;
        if dst_y < 0 || dst_y >= win_h as i32 {
            continue;
        }
        let sy = ((dy as i64) * (snap.img_h as i64) / (ih as i64)) as usize;
        for dx in 0..iw {
            let dst_x = x + dx;
            if dst_x < 0 || dst_x >= win_w as i32 {
                continue;
            }
            let sx = ((dx as i64) * (snap.img_w as i64) / (iw as i64)) as usize;
            let src_idx = (sy * snap.img_w + sx) * 4;
            let r = snap.img_rgba[src_idx];
            let g = snap.img_rgba[src_idx + 1];
            let b = snap.img_rgba[src_idx + 2];
            let a = snap.img_rgba[src_idx + 3];

            // Blend over black.
            let out_r = ((r as u16 * a as u16) / 255) as u8;
            let out_g = ((g as u16 * a as u16) / 255) as u8;
            let out_b = ((b as u16 * a as u16) / 255) as u8;

            put(dst_x, dst_y, out_r, out_g, out_b);
        }
    }
}

fn run_frame_display(mut api: ITraceAPI, output_path: Option<String>) -> bool {
    let event_loop = EventLoop::new();
    let primary_monitor = event_loop.primary_monitor();

    // Optional: allow non-interactive sanity runs by exiting when rendering finishes.
    // Default behavior matches Java (window stays open).
    let auto_exit_on_finish = std::env::var("ITRACE_FRAME_AUTO_EXIT")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let (tx, rx) = crossbeam_channel::unbounded::<FrameUserEvent>();
    let mut display = FrameDisplay::new(tx, output_path);
    let view_state: FrameViewState = display.view_state();

    let _render_thread = std::thread::spawn(move || {
            if !api.render_with_display(&mut display) {
            UI::print_error(Module::API, "Render failed".to_string());
        }
    });

    let window = WindowBuilder::new()
        .with_title("iTrace v0.1.0")
        .with_inner_size(LogicalSize::new(640.0, 480.0))
        .build(&event_loop)
        .expect("failed to create window");

    let mut win_size = window.inner_size();
    let mut pixels = {
        let surface = SurfaceTexture::new(win_size.width, win_size.height, &window);
        Pixels::new(win_size.width, win_size.height, surface).expect("failed to create Pixels")
    };

    let mut ctrl_down = false;
    let mut dragging = false;
    let mut zooming = false;
    let mut last_cursor = (0.0f32, 0.0f32);
    let mut last_generation: u64 = 0;
    let mut cached_snap: Option<FrameSnapshot> = None;

    window.set_cursor_visible(true);

    event_loop.run(move |event, _target, control_flow| {
            // We use a small tick so we can poll the render-thread channel even when
            // there are no window events (crossbeam_channel does not wake winit).
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(16));

            match event {
                Event::WindowEvent { event, .. } => match event {
                    WindowEvent::CloseRequested => {
                        *control_flow = ControlFlow::Exit;
                    }
                    WindowEvent::Resized(size) => {
                        win_size = size;
                        let _ = pixels.resize_surface(size.width, size.height);
                        let _ = pixels.resize_buffer(size.width, size.height);
                        window.request_redraw();
                    }
                    WindowEvent::ModifiersChanged(m) => {
                        ctrl_down = m.ctrl();
                    }
                    WindowEvent::KeyboardInput { input, .. } => {
                        if input.state == ElementState::Pressed {
                            if input.virtual_keycode == Some(VirtualKeyCode::Escape) {
                                *control_flow = ControlFlow::Exit;
                            }
                        }
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        let (mx2, my2) = (position.x as f32, position.y as f32);
                        if dragging || zooming {
                            let dx = (mx2 - last_cursor.0) as i32;
                            let dy = (my2 - last_cursor.1) as i32;
                            if dragging {
                                view_state.drag(dx, dy);
                            }
                            if zooming {
                                view_state.zoom(dx, dy, win_size.width as f32, win_size.height as f32);
                            }
                            window.request_redraw();
                        }
                        last_cursor = (mx2, my2);
                    }
                    WindowEvent::MouseInput { state, button, .. } => {
                        if state == ElementState::Pressed {
                            match button {
                                MouseButton::Left => {
                                    dragging = true;
                                    zooming = false;
                                }
                                MouseButton::Right => {
                                    zooming = true;
                                    dragging = false;
                                }
                                MouseButton::Middle => {
                                    dragging = false;
                                    zooming = false;
                                    if ctrl_down {
                                        view_state.fit(win_size.width as f32, win_size.height as f32);
                                    } else {
                                        view_state.reset();
                                    }
                                }
                                _ => {}
                            }
                            window.request_redraw();
                        } else {
                            // Match Java: mouseReleased calls mouseDragged(e) before stopping.
                            dragging = false;
                            zooming = false;
                            window.request_redraw();
                        }
                    }
                    WindowEvent::MouseWheel { delta, .. } => {
                        let wheel_rot = match delta {
                            MouseScrollDelta::LineDelta(_, y) => y,
                            MouseScrollDelta::PixelDelta(p) => {
                                // Approx: 1 "notch" per ~60 px.
                                (p.y as f32 / 60.0).round()
                            }
                        };
                        if wheel_rot != 0.0 {
                            let dx = (-20.0 * wheel_rot) as i32;
                            view_state.zoom(dx, 0, win_size.width as f32, win_size.height as f32);
                            window.request_redraw();
                        }
                    }
                    _ => {}
                },

                Event::MainEventsCleared => {
                    // Drain render->UI notifications.
                    for ev in rx.try_iter() {
                        match ev {
                            FrameUserEvent::RequestRedraw => {
                                window.request_redraw();
                            }
                            FrameUserEvent::ImageBegin { width, height } => {
                                let w = width.max(1) as u32;
                                let h = height.max(1) as u32;

                                // Match Java FrameDisplay: if too big for the screen, use screen-200 and fit.
                                let mut need_fit = false;
                                if let Some(monitor) = window.current_monitor().or_else(|| primary_monitor.clone()) {
                                    let screen = monitor.size();
                                    let max_w = screen.width.saturating_sub(200).max(100);
                                    let max_h = screen.height.saturating_sub(200).max(100);
                                    if w >= max_w || h >= max_h {
                                        window.set_inner_size(winit::dpi::PhysicalSize::new(max_w, max_h));
                                        need_fit = true;
                                    } else {
                                        window.set_inner_size(winit::dpi::PhysicalSize::new(w, h));
                                    }
                                } else {
                                    window.set_inner_size(winit::dpi::PhysicalSize::new(w, h));
                                }

                                // Force pixel surface resize.
                                win_size = window.inner_size();
                                let _ = pixels.resize_surface(win_size.width, win_size.height);
                                let _ = pixels.resize_buffer(win_size.width, win_size.height);

                                if need_fit {
                                    view_state.fit(win_size.width as f32, win_size.height as f32);
                                }
                                window.request_redraw();
                            }
                            FrameUserEvent::RenderFinished => {
                                if auto_exit_on_finish {
                                    *control_flow = ControlFlow::Exit;
                                } else {
                                    // Window stays open, matching Java.
                                    window.request_redraw();
                                }
                            }
                        }
                    }
                }

                Event::RedrawRequested(_) => {
                    let gen = view_state.generation();
                    if gen != last_generation {
                        cached_snap = Some(view_state.snapshot());
                        last_generation = gen;
                    }
                    let Some(snap) = cached_snap.as_ref() else {
                        return;
                    };

                    draw_preview(pixels.frame_mut(), win_size.width, win_size.height, snap);
                    if pixels.render().is_err() {
                        *control_flow = ControlFlow::Exit;
                    }
                }
                _ => {}
            }
        });

    // Unreachable on winit 0.28 (event loop does not return).
    #[allow(unreachable_code)]
    true
}

fn main() {
    let mut args = env::args().skip(1);

    let mut scene_path: Option<String> = None;
    let mut output_path: Option<String> = None;
    let mut width: Option<i32> = None;
    let mut height: Option<i32> = None;
    let mut sampler: Option<String> = Some("bucket".to_string());
    let mut threads: Option<i32> = None;
    let mut accel: Option<String> = None;
    let mut aa_min: Option<i32> = None;
    let mut aa_max: Option<i32> = None;
    let mut aa_samples: Option<i32> = None;
    let mut aa_jitter: Option<bool> = None;
    let mut gi_samples: Option<i32> = None;
    let mut gi_engine: Option<String> = None;
    let mut no_gi: bool = false;
    let mut display_mode: Option<String> = None;
    let mut exposure_stops: Option<f32> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" => {
                output_path = args.next();
            }
            "--width" => {
                width = args.next().and_then(|v| v.parse::<i32>().ok());
            }
            "--height" => {
                height = args.next().and_then(|v| v.parse::<i32>().ok());
            }
            "--sampler" => {
                sampler = args.next();
            }
            "--threads" => {
                threads = args.next().and_then(|v| v.parse::<i32>().ok());
            }
            "--accel" => {
                accel = args.next();
            }
            "--aa-min" => {
                aa_min = args.next().and_then(|v| v.parse::<i32>().ok());
            }
            "--aa-max" => {
                aa_max = args.next().and_then(|v| v.parse::<i32>().ok());
            }
            "--aa-samples" => {
                aa_samples = args.next().and_then(|v| v.parse::<i32>().ok());
            }
            "--aa-jitter" => {
                aa_jitter = Some(true);
            }
            "--gi-samples" => {
                gi_samples = args.next().and_then(|v| v.parse::<i32>().ok());
            }
            "--gi-engine" => {
                gi_engine = args.next();
            }
            "--no-gi" => {
                no_gi = true;
            }
            "--display" => {
                display_mode = args.next();
            }
            "--exposure" => {
                exposure_stops = args.next().and_then(|v| v.parse::<f32>().ok());
            }
            _ if !arg.starts_with('-') && scene_path.is_none() => {
                scene_path = Some(arg);
            }
            _ => {
                print_usage();
                process::exit(1);
            }
        }
    }

    let scene_path = scene_path.unwrap_or_else(|| {
        print_usage();
        process::exit(1);
    });

    let mut api = ITraceAPI::new();

    // Match Java startup diagnostics.
    run_system_check();

    // Parse the scene file; add its parent directory to search paths for textures/includes.
    let scene_parent = Path::new(&scene_path).parent().map(|p| p.to_path_buf());
    let ok = api.include_with_base(scene_parent.as_deref(), &scene_path);
    if !ok {
        UI::print_error(Module::API, format!("Failed to parse scene: {}", scene_path));
        process::exit(1);
    }

    // CLI overrides for options.
    if let Some(w) = width {
        api.parameter_int("resolutionX", w);
    }
    if let Some(h) = height {
        api.parameter_int("resolutionY", h);
    }
    if let Some(s) = sampler.clone() {
        api.parameter_string("sampler", &s);
    }
    if let Some(t) = threads {
        api.parameter_int("threads", t);
    }
    if let Some(a) = accel.as_deref() {
        api.parameter_string("accel", a);
    }
    if let Some(v) = aa_min {
        api.parameter_int("aa.min", v);
    }
    if let Some(v) = aa_max {
        api.parameter_int("aa.max", v);
    }
    if let Some(v) = aa_samples {
        api.parameter_int("aa.samples", v);
    }
    if let Some(v) = aa_jitter {
        api.parameter_bool("aa.jitter", v);
    }
    if let Some(v) = gi_samples {
        api.parameter_int("gi.path.samples", v);
    }
    if no_gi {
        api.parameter_string("gi.engine", "none");
    } else if let Some(name) = gi_engine.as_deref() {
        api.parameter_string("gi.engine", name);
    }
    if let Some(out) = output_path.clone() {
        api.parameter_string("output", &out);
    }
    if let Some(stops) = exposure_stops {
        api.parameter_float("exposure", stops);
    }
    // Apply any overrides collected above.
    let _ = api.options("cli");

    if display_mode.as_deref() == Some("frame") {
        // Match Java FrameDisplay: optionally save on render end if --output is provided.
        let ok = run_frame_display(api, output_path);
        if !ok {
            process::exit(1);
        }
        return;
    }

    let display_output = output_path.as_deref();
        if !api.render(display_output) {
        UI::print_error(Module::API, "Render failed".to_string());
        process::exit(1);
    }
}
