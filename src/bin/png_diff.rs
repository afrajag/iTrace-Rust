use std::env;
use std::path::Path;

use image::{GenericImageView, ImageBuffer, Rgb};

#[derive(Clone, Copy, Debug)]
struct WorstPixel {
    x: u32,
    y: u32,
    // Sum of absolute deltas across RGB
    abs_sum: u16,
    // Max absolute delta among RGB
    abs_max: u8,
    da: [u8; 3],
    db: [u8; 3],
}

fn usage_and_exit(msg: &str) -> ! {
    eprintln!("{msg}");
    eprintln!(
        "Usage: png_diff <a.png> <b.png> [--out <diff.png>] [--scale <n>] [--roi x0,y0,x1,y1]\n\
         Computes MAE/RMSE/PSNR and writes an amplified absolute-difference image.\n\
         Defaults: --out /tmp/diff.png --scale 4"
    );
    std::process::exit(2);
}

fn parse_roi(s: &str) -> Option<(u32, u32, u32, u32)> {
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 4 {
        return None;
    }
    let x0 = parts[0].parse::<u32>().ok()?;
    let y0 = parts[1].parse::<u32>().ok()?;
    let x1 = parts[2].parse::<u32>().ok()?;
    let y1 = parts[3].parse::<u32>().ok()?;
    Some((x0, y0, x1, y1))
}

fn parse_args() -> (String, String, String, f32, Option<(u32, u32, u32, u32)>) {
    let mut it = env::args().skip(1);
    let a = it.next().unwrap_or_default();
    let b = it.next().unwrap_or_default();
    if a.is_empty() || b.is_empty() {
        usage_and_exit("error: missing input files");
    }

    let mut out = String::from("/tmp/diff.png");
    let mut scale: f32 = 4.0;
    let mut roi: Option<(u32, u32, u32, u32)> = None;

    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--out" => {
                out = it.next().unwrap_or_else(|| usage_and_exit("error: --out needs a value"));
            }
            "--scale" => {
                let v = it
                    .next()
                    .unwrap_or_else(|| usage_and_exit("error: --scale needs a value"));
                scale = v
                    .parse::<f32>()
                    .unwrap_or_else(|_| usage_and_exit("error: --scale must be a number"));
                if !scale.is_finite() || scale <= 0.0 {
                    usage_and_exit("error: --scale must be > 0");
                }
            }
            "--roi" => {
                let v = it.next().unwrap_or_else(|| usage_and_exit("error: --roi needs a value"));
                roi = parse_roi(&v).or_else(|| usage_and_exit("error: --roi must be x0,y0,x1,y1 (u32)"));
            }
            _ => usage_and_exit(&format!("error: unknown arg: {arg}")),
        }
    }

    (a, b, out, scale, roi)
}

fn main() {
    let (a_path, b_path, out_path, scale, roi) = parse_args();

    let a_img = image::open(&a_path).unwrap_or_else(|e| {
        eprintln!("failed to open {a_path}: {e}");
        std::process::exit(1);
    });
    let b_img = image::open(&b_path).unwrap_or_else(|e| {
        eprintln!("failed to open {b_path}: {e}");
        std::process::exit(1);
    });

    let (aw, ah) = a_img.dimensions();
    let (bw, bh) = b_img.dimensions();
    if aw != bw || ah != bh {
        eprintln!("dimension mismatch: {a_path} is {aw}x{ah}, {b_path} is {bw}x{bh}");
        std::process::exit(1);
    }

    let a = a_img.to_rgb8();
    let b = b_img.to_rgb8();

    let roi = roi.map(|(mut x0, mut y0, mut x1, mut y1)| {
        if x0 > x1 {
            std::mem::swap(&mut x0, &mut x1);
        }
        if y0 > y1 {
            std::mem::swap(&mut y0, &mut y1);
        }
        if x1 >= aw || y1 >= ah {
            usage_and_exit("error: --roi must be within image bounds");
        }
        (x0, y0, x1, y1)
    });

    let mut diff: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(aw, ah);

    let mut sum_abs: f64 = 0.0;
    let mut sum_sq: f64 = 0.0;

    let mut n_roi: f64 = 0.0;

    let mut worst: Vec<WorstPixel> = Vec::with_capacity(16);
    let mut worst_roi: Vec<WorstPixel> = Vec::with_capacity(16);

    let mut sum_abs_roi: f64 = 0.0;
    let mut sum_sq_roi: f64 = 0.0;

    for y in 0..ah {
        for x in 0..aw {
            let pa = a.get_pixel(x, y).0;
            let pb = b.get_pixel(x, y).0;

            let in_roi = roi.is_some_and(|(x0, y0, x1, y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1);

            let mut d = [0u8; 3];
            let mut abs_sum_u16: u16 = 0;
            let mut abs_max_u8: u8 = 0;
            for c in 0..3 {
                let da = pa[c] as f64;
                let db = pb[c] as f64;
                let delta = (da - db).abs();
                sum_abs += delta;
                sum_sq += delta * delta;

                if in_roi {
                    sum_abs_roi += delta;
                    sum_sq_roi += delta * delta;
                }

                let delta_u8 = delta.round().clamp(0.0, 255.0) as u8;
                abs_sum_u16 = abs_sum_u16.saturating_add(delta_u8 as u16);
                abs_max_u8 = abs_max_u8.max(delta_u8);

                let amplified = (delta as f32 * scale).round().clamp(0.0, 255.0) as u8;
                d[c] = amplified;
            }

            // Track top 10 pixels by abs_sum (tie-breaker abs_max).
            let candidate = WorstPixel {
                x,
                y,
                abs_sum: abs_sum_u16,
                abs_max: abs_max_u8,
                da: pa,
                db: pb,
            };
            worst.push(candidate);

            if in_roi {
                worst_roi.push(candidate);
            }

            diff.put_pixel(x, y, Rgb(d));
        }
    }

    if let Some((x0, y0, x1, y1)) = roi {
        let w = (x1 - x0 + 1) as f64;
        let h = (y1 - y0 + 1) as f64;
        n_roi = w * h * 3.0;
    }

    let n = (aw as f64) * (ah as f64) * 3.0;
    let mae = sum_abs / n;
    let mse = sum_sq / n;
    let rmse = mse.sqrt();

    let (mae_roi, rmse_roi, psnr_roi) = if n_roi > 0.0 {
        let mae_r = sum_abs_roi / n_roi;
        let mse_r = sum_sq_roi / n_roi;
        let rmse_r = mse_r.sqrt();
        let psnr_r = if mse_r == 0.0 {
            f64::INFINITY
        } else {
            20.0 * (255.0 / rmse_r).log10()
        };
        (Some(mae_r), Some(rmse_r), Some(psnr_r))
    } else {
        (None, None, None)
    };

    let psnr = if mse == 0.0 {
        f64::INFINITY
    } else {
        // PSNR = 20 log10(MAX/RMSE)
        20.0 * (255.0 / rmse).log10()
    };

    println!("A: {a_path}");
    println!("B: {b_path}");
    println!("Pixels: {}x{} (channels=3)", aw, ah);
    println!("MAE:  {:.6}", mae);
    println!("RMSE: {:.6}", rmse);
    if psnr.is_infinite() {
        println!("PSNR: +inf dB");
    } else {
        println!("PSNR: {:.3} dB", psnr);
    }

    if let (Some((x0, y0, x1, y1)), Some(mae_r), Some(rmse_r), Some(psnr_r)) = (roi, mae_roi, rmse_roi, psnr_roi) {
        println!("ROI: x=[{x0}..{x1}] y=[{y0}..{y1}]");
        println!("ROI MAE:  {:.6}", mae_r);
        println!("ROI RMSE: {:.6}", rmse_r);
        if psnr_r.is_infinite() {
            println!("ROI PSNR: +inf dB");
        } else {
            println!("ROI PSNR: {:.3} dB", psnr_r);
        }
    }

    // Report worst offenders.
    worst.sort_by(|p, q| {
        q.abs_sum
            .cmp(&p.abs_sum)
            .then_with(|| q.abs_max.cmp(&p.abs_max))
            .then_with(|| p.y.cmp(&q.y))
            .then_with(|| p.x.cmp(&q.x))
    });
    let top_n = 10usize.min(worst.len());
    if top_n > 0 {
        let w0 = worst[0];
        println!(
            "Worst pixel: ({}, {}) abs_sum={} abs_max={} A={:?} B={:?}",
            w0.x, w0.y, w0.abs_sum, w0.abs_max, w0.da, w0.db
        );
        println!("Top {top_n} worst pixels:");
        for (i, w) in worst.iter().take(top_n).enumerate() {
            println!(
                "#{:02}: ({}, {}) abs_sum={} abs_max={} A={:?} B={:?}",
                i + 1,
                w.x,
                w.y,
                w.abs_sum,
                w.abs_max,
                w.da,
                w.db
            );
        }
    }

    if !worst_roi.is_empty() {
        worst_roi.sort_by(|p, q| {
            q.abs_sum
                .cmp(&p.abs_sum)
                .then_with(|| q.abs_max.cmp(&p.abs_max))
                .then_with(|| p.y.cmp(&q.y))
                .then_with(|| p.x.cmp(&q.x))
        });
        let top_n = 10usize.min(worst_roi.len());
        let w0 = worst_roi[0];
        println!(
            "Worst ROI pixel: ({}, {}) abs_sum={} abs_max={} A={:?} B={:?}",
            w0.x, w0.y, w0.abs_sum, w0.abs_max, w0.da, w0.db
        );
        println!("Top {top_n} worst ROI pixels:");
        for (i, w) in worst_roi.iter().take(top_n).enumerate() {
            println!(
                "ROI#{:02}: ({}, {}) abs_sum={} abs_max={} A={:?} B={:?}",
                i + 1,
                w.x,
                w.y,
                w.abs_sum,
                w.abs_max,
                w.da,
                w.db
            );
        }
    }

    let out_p = Path::new(&out_path);
    if let Some(parent) = out_p.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    diff.save(out_p).unwrap_or_else(|e| {
        eprintln!("failed to save diff image {out_path}: {e}");
        std::process::exit(1);
    });

    println!("Wrote diff image: {out_path} (abs diff * {scale})");
}
