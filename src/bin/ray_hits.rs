use std::env;
use std::path::PathBuf;

use itrace::core::ray::Ray;
use itrace::core::IntersectionState;
use itrace::core::TriangleMesh;
use itrace::itrace_api::ITraceAPI;

fn usage() -> ! {
    eprintln!(
        "Usage: ray_hits <scene.itr> <ox> <oy> <oz> <dx> <dy> <dz> <instanceName...>\n\nExample:\n  ray_hits ../Rust_from_Java/examples/test.itr -18.19 8.97 -0.93 0.9085541 -0.3977698 -0.1277056 teapot_1"
    );
    std::process::exit(2);
}

fn parse_f32(s: &str) -> f32 {
    s.parse::<f32>().unwrap_or_else(|_| {
        eprintln!("Invalid float: {s}");
        std::process::exit(2);
    })
}

fn main() {
    let mut args = env::args().skip(1);
    let scene_path = args.next().unwrap_or_else(|| usage());

    let ox = args.next().map(|s| parse_f32(&s)).unwrap_or_else(|| usage());
    let oy = args.next().map(|s| parse_f32(&s)).unwrap_or_else(|| usage());
    let oz = args.next().map(|s| parse_f32(&s)).unwrap_or_else(|| usage());
    let dx = args.next().map(|s| parse_f32(&s)).unwrap_or_else(|| usage());
    let dy = args.next().map(|s| parse_f32(&s)).unwrap_or_else(|| usage());
    let dz = args.next().map(|s| parse_f32(&s)).unwrap_or_else(|| usage());

    let instance_names: Vec<String> = args.collect();
    if instance_names.is_empty() {
        usage();
    }

    let scene_abs: PathBuf = PathBuf::from(&scene_path);
    let scene_abs = scene_abs
        .canonicalize()
        .unwrap_or_else(|_| {
            eprintln!("Could not resolve scene path: {scene_path}");
            std::process::exit(2);
        });

    let mut api = ITraceAPI::new();
    let scene_parent = scene_abs.parent();
    if !api.include_with_base(scene_parent, scene_abs.to_str().unwrap()) {
        eprintln!("Scene parse failed");
        std::process::exit(1);
    }

    for inst_name in instance_names {
        let Some(inst) = api.lookup_instance(&inst_name) else {
            println!("{inst_name}: <missing instance>");
            continue;
        };

        // Accel path (instance -> geometry accel)
        let mut ray_accel = Ray::new(ox, oy, oz, dx, dy, dz);
        let mut istate_accel = IntersectionState::new();
        istate_accel.set_time(0.0);
        inst.intersect(&mut ray_accel, &mut istate_accel);

        // Brute-force path (instance transform + primitive list loop)
        let mut ray_brute_world = Ray::new(ox, oy, oz, dx, dy, dz);
        let mut brute_hit = false;
        let mut brute_t = f32::INFINITY;
        let mut brute_id: i32 = -1;

        let mut debug_tris: Option<([itrace::math::Point3; 3], [itrace::math::Point3; 3])> = None;

        if let Some(geom) = inst.geometry() {
            if let Some(prims) = geom.get_primitive_list() {
                if let Some(tm) = prims.as_any().downcast_ref::<TriangleMesh>() {
                    let mut t7616 = [itrace::math::Point3::default(); 3];
                    let mut t21410 = [itrace::math::Point3::default(); 3];
                    tm.get_triangle_points(7616, &mut t7616);
                    tm.get_triangle_points(21410, &mut t21410);
                    debug_tris = Some((t7616, t21410));
                }

                let w2o = inst.world_to_object(0.0);
                let mut ray_local = ray_brute_world.transform(Some(&w2o));
                let mut istate_local = IntersectionState::new();
                istate_local.set_time(0.0);
                istate_local.current = (inst.as_ref()) as *const _;

                let n = prims.get_num_primitives();
                for pid in 0..n {
                    prims.intersect_primitive(&mut ray_local, pid, &mut istate_local);
                }

                if istate_local.hit() {
                    brute_hit = true;
                    brute_t = ray_local.get_max();
                    brute_id = istate_local.id;
                    ray_brute_world.set_max(brute_t);
                }
            }
        }

        if !istate_accel.hit() && !brute_hit {
            println!("{inst_name}: hit=false");
            continue;
        }

        if istate_accel.hit() {
            let px = ray_accel.ox + ray_accel.dx * ray_accel.get_max();
            let py = ray_accel.oy + ray_accel.dy * ray_accel.get_max();
            let pz = ray_accel.oz + ray_accel.dz * ray_accel.get_max();
            print!(
                "{inst_name}: accel hit=true t={:.9} prim_id={} p=({:.9},{:.9},{:.9})",
                ray_accel.get_max(),
                istate_accel.id,
                px,
                py,
                pz
            );
        } else {
            print!("{inst_name}: accel hit=false");
        }

        if brute_hit {
            let px = ray_brute_world.ox + ray_brute_world.dx * ray_brute_world.get_max();
            let py = ray_brute_world.oy + ray_brute_world.dy * ray_brute_world.get_max();
            let pz = ray_brute_world.oz + ray_brute_world.dz * ray_brute_world.get_max();
            println!(
                " | brute hit=true t={:.9} prim_id={} p=({:.9},{:.9},{:.9})",
                brute_t, brute_id, px, py, pz
            );
        } else {
            println!(" | brute hit=false");
        }

        if let Some((t7616, t21410)) = debug_tris {
            println!(
                "  tri[7616] obj: ({:.6},{:.6},{:.6}) ({:.6},{:.6},{:.6}) ({:.6},{:.6},{:.6})",
                t7616[0].x, t7616[0].y, t7616[0].z,
                t7616[1].x, t7616[1].y, t7616[1].z,
                t7616[2].x, t7616[2].y, t7616[2].z
            );
            println!(
                "  tri[21410] obj: ({:.6},{:.6},{:.6}) ({:.6},{:.6},{:.6}) ({:.6},{:.6},{:.6})",
                t21410[0].x, t21410[0].y, t21410[0].z,
                t21410[1].x, t21410[1].y, t21410[1].z,
                t21410[2].x, t21410[2].y, t21410[2].z
            );
        }
    }
}
