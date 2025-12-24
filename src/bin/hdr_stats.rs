use std::env;
use std::path::Path;

use itrace::image::{BitmapReader, HdrBitmapIO};

fn main() {
    let mut args = env::args().skip(1);
    let path = args.next().unwrap_or_else(|| {
        eprintln!("Usage: hdr_stats <file.hdr>");
        std::process::exit(2);
    });

    let path = Path::new(&path);
    if !path.exists() {
        eprintln!("File not found: {}", path.display());
        std::process::exit(2);
    }

    let io = HdrBitmapIO;
    let bmp = io.load(path.to_str().unwrap(), true).expect("hdr load");

    let mut max_rgb = 0.0f32;
    let mut max_lum = 0.0f32;
    let mut min_nonzero = f32::INFINITY;
    let mut nonzero = 0u64;

    for y in 0..bmp.height() {
        for x in 0..bmp.width() {
            let c = bmp.get_pixel(x, y);
            let mx = c.max();
            if mx > 0.0 {
                nonzero += 1;
                if mx < min_nonzero {
                    min_nonzero = mx;
                }
            }
            if mx > max_rgb {
                max_rgb = mx;
            }
            let lum = c.luminance();
            if lum > max_lum {
                max_lum = lum;
            }
        }
    }

    println!("{}x{} nonzero_pixels={}", bmp.width(), bmp.height(), nonzero);
    println!("max_rgb={:.9}", max_rgb);
    println!("max_lum={:.9}", max_lum);
    if min_nonzero.is_finite() {
        println!("min_nonzero_rgb={:.9}", min_nonzero);
    }
}
