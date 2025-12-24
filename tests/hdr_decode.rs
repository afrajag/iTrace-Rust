use std::path::Path;
use std::{fs, time::{SystemTime, UNIX_EPOCH}};

use itrace::image::{BitmapReader, Color, HdrBitmapIO};

#[test]
fn sky_small_hdr_decodes_non_black() {
    let path = Path::new("../Java/examples/sky_small.hdr");
    assert!(path.exists(), "expected test HDR to exist at {}", path.display());

    let io = HdrBitmapIO;
    let bmp = io.load(path.to_str().unwrap(), true).expect("hdr load");
    assert!(bmp.width() > 0 && bmp.height() > 0);

    let mut max_lum = 0.0f32;
    for y in 0..bmp.height() {
        for x in 0..bmp.width() {
            let c = bmp.get_pixel(x, y);
            max_lum = max_lum.max(c.luminance());
        }
    }

    assert!(max_lum > 0.0, "decoded HDR appears fully black (max_lum={})", max_lum);
}

#[test]
fn hdr_loader_preserves_row_order() {
    // Build a tiny 2x2 HDR in raw RGBE form (no scanline RLE), with distinct rows.
    // File order (top->bottom):
    //   y=0: RED, GREEN
    //   y=1: BLUE, WHITE
    // The Rust loader should preserve that order.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("itrace_hdr_flip_{nanos}.hdr"));

    let header = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 2 +X 2\n";

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(header);

    let rgbe_bytes = |c: Color| -> [u8; 4] {
        let rgbe = c.to_rgbe_packed();
        [
            ((rgbe >> 24) & 0xFF) as u8,
            ((rgbe >> 16) & 0xFF) as u8,
            ((rgbe >> 8) & 0xFF) as u8,
            (rgbe & 0xFF) as u8,
        ]
    };

    // y=0 (top in file)
    bytes.extend_from_slice(&rgbe_bytes(Color::RED));
    bytes.extend_from_slice(&rgbe_bytes(Color::GREEN));
    // y=1
    bytes.extend_from_slice(&rgbe_bytes(Color::BLUE));
    bytes.extend_from_slice(&rgbe_bytes(Color::WHITE));

    fs::write(&path, &bytes).expect("write test hdr");

    let io = HdrBitmapIO;
    let bmp = io.load(path.to_str().unwrap(), true).expect("hdr load");
    assert_eq!(bmp.width(), 2);
    assert_eq!(bmp.height(), 2);

    // Top-left should match the first pixel in the file (RED-ish).
    let c00 = bmp.get_pixel(0, 0);
    assert!(c00.r > c00.g && c00.r > c00.b, "expected (0,0) to be red-ish; got {c00:?}");

    // Bottom-left should match the third pixel in the file (BLUE-ish).
    let c01 = bmp.get_pixel(0, 1);
    assert!(c01.b > c01.r && c01.b > c01.g, "expected (0,1) to be blue-ish; got {c01:?}");

    let _ = fs::remove_file(&path);
}
