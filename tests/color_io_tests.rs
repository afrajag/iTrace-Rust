use itrace::image::{Bitmap, BitmapReader, BitmapWriter, Color, ColorFactory, HdrBitmapIO, PngBitmapIO, TgaBitmapIO};
use itrace::image::rgb_space::RgbSpace;

fn approx_eq(a: f32, b: f32, eps: f32) -> bool { (a - b).abs() <= eps }

fn color_eq(c: Color, d: Color, eps: f32) -> bool {
    let [cr, cg, cb] = c.rgb();
    let [dr, dg, db] = d.rgb();
    approx_eq(cr, dr, eps) && approx_eq(cg, dg, eps) && approx_eq(cb, db, eps)
}

#[test]
fn color_factory_srgb_non_linear_roundtrip() {
    let c = ColorFactory::create_color(Some("sRGB nonlinear"), &[0.25, 0.5, 0.75]).unwrap();
    let xyz = RgbSpace::srgb().convert_rgb_to_xyz(&c);
    let back = RgbSpace::srgb().convert_xyz_to_rgb(&xyz);
    assert!(color_eq(c, back, 1e-4));
}

#[test]
fn color_factory_xyz() {
    let c = ColorFactory::create_color(Some("XYZ"), &[0.3, 0.4, 0.3]).unwrap();
    let xyz = RgbSpace::srgb().convert_rgb_to_xyz(&c);
    assert!(approx_eq(xyz.x, 0.3, 1e-5));
    assert!(approx_eq(xyz.y, 0.4, 1e-5));
    assert!(approx_eq(xyz.z, 0.3, 1e-5));
}

#[test]
fn color_factory_blackbody() {
    let c = ColorFactory::create_color(Some("blackbody"), &[6500.0]).unwrap();
    let xyz = RgbSpace::srgb().convert_rgb_to_xyz(&c);
    assert!(xyz.x > 0.0 && xyz.y > 0.0 && xyz.z > 0.0);
}

#[test]
fn color_factory_spectrum() {
    let data = vec![0.1, 0.2, 0.3, 0.4, 0.5];
    let c = ColorFactory::create_color(Some("spectrum 400 700"), &data).unwrap();
    let xyz = RgbSpace::srgb().convert_rgb_to_xyz(&c);
    assert!(xyz.x > 0.0 && xyz.y > 0.0 && xyz.z > 0.0);
}

fn write_and_read<W: BitmapWriter, R: BitmapReader>(writer: &W, reader: &R, fname: &str, is_linear: bool) {
    let mut bmp = Bitmap::new(2, 2, Color::BLACK);
    bmp.set_pixel(0, 0, Color::new(0.1, 0.2, 0.3));
    bmp.set_pixel(1, 0, Color::new(0.4, 0.5, 0.6));
    bmp.set_pixel(0, 1, Color::new(0.7, 0.8, 0.9));
    bmp.set_pixel(1, 1, Color::new(1.0, 0.0, 0.0));

    writer.save(fname, &bmp).expect("write");
    let round = reader.load(fname, is_linear).expect("read");

    for y in 0..2 {
        for x in 0..2 {
            let a = bmp.get_pixel(x, y);
            let b = round.get_pixel(x, y);
            assert!(color_eq(a, b, 1e-2), "pixel mismatch at ({}, {}): {:?} vs {:?}", x, y, a, b);
        }
    }
}

#[test]
fn bitmap_roundtrip_png() {
    let writer = PngBitmapIO;
    let reader = PngBitmapIO;
    write_and_read(&writer, &reader, "/tmp/itrace_test.png", false);
}

#[test]
fn bitmap_roundtrip_tga() {
    let writer = TgaBitmapIO;
    let reader = TgaBitmapIO;
    write_and_read(&writer, &reader, "/tmp/itrace_test.tga", false);
}

#[test]
fn bitmap_roundtrip_hdr() {
    let writer = HdrBitmapIO;
    let reader = HdrBitmapIO;
    write_and_read(&writer, &reader, "/tmp/itrace_test.hdr", true);
}
