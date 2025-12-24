use std::env;

use itrace::core::TextureCache;
use itrace::math::{OrthoNormalBasis, Vector3};

fn main() {
    let mut args = env::args().skip(1);
    let hdr = args.next().unwrap_or_else(|| {
        eprintln!("Usage: ibl_uv <hdr> <dx> <dy> <dz> [cx cy cz ux uy uz]");
        std::process::exit(2);
    });
    let dx: f32 = args.next().unwrap().parse().unwrap();
    let dy: f32 = args.next().unwrap().parse().unwrap();
    let dz: f32 = args.next().unwrap().parse().unwrap();

    let mut dir_world = Vector3::new(dx, dy, dz);
    dir_world.normalize();

    // Match IBLLight basis setup (defaults to the Java defaults if not provided).
    let cx: f32 = args.next().unwrap_or_else(|| "0".into()).parse().unwrap();
    let cy: f32 = args.next().unwrap_or_else(|| "0".into()).parse().unwrap();
    let cz: f32 = args.next().unwrap_or_else(|| "-1".into()).parse().unwrap();
    let ux: f32 = args.next().unwrap_or_else(|| "0".into()).parse().unwrap();
    let uy: f32 = args.next().unwrap_or_else(|| "1".into()).parse().unwrap();
    let uz: f32 = args.next().unwrap_or_else(|| "0".into()).parse().unwrap();

    let center = Vector3::new(cx, cy, cz);
    let up = Vector3::new(ux, uy, uz);
    let mut basis = OrthoNormalBasis::make_from_wv(&center, &up);
    basis.swap_wu();
    basis.flip_v();

    let dir_local = basis.untransform(&dir_world);

    // Match Java ImageBasedLight.getColor().
    let phi = dir_local.y.acos();
    let theta = dir_local.z.atan2(dir_local.x);
    let mut u = 0.5 - 0.5 * theta / std::f32::consts::PI;
    u -= u.floor();
    let v = phi / std::f32::consts::PI;

    let tex = TextureCache::get_texture(&hdr, false);
    let c = tex.get_pixel(u, v);

    println!("center=({:.9},{:.9},{:.9}) up=({:.9},{:.9},{:.9})", center.x, center.y, center.z, up.x, up.y, up.z);
    println!("dir_world=({:.9},{:.9},{:.9})", dir_world.x, dir_world.y, dir_world.z);
    println!("dir_local=({:.9},{:.9},{:.9})", dir_local.x, dir_local.y, dir_local.z);
    println!("u={:.9} v={:.9}", u, v);
    println!("tex_rgb=({:.9},{:.9},{:.9}) lum={:.9}", c.r, c.g, c.b, c.luminance());
}
