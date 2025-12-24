use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use itrace::ITraceAPI;

fn temp_root_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock went backwards")
        .as_nanos();
    std::env::temp_dir().join(format!("itrace_itr_parser_smoke_{}", nanos))
}

#[test]
fn itr_yaml_parses_and_includes_work() {
    let root = temp_root_dir();
    fs::create_dir_all(&root).expect("mkdir root");

    let include_path = root.join("inc.itr");
    fs::write(
        &include_path,
        r#"
scene:
  - type: diffuse_shader
    values:
      name: gray
      color: { r: 0.5, g: 0.5, b: 0.5 }

  - type: plane
    values:
      name: floor
      center: { x: 0, y: 0, z: 0 }
      normal: { x: 0, y: 1, z: 0 }
"#,
    )
    .expect("write include");

    let main_path = root.join("main.itr");
    fs::write(
        &main_path,
        r#"
name: main
include:
  - inc.itr
image:
  resolutionX: 16
  resolutionY: 12
  aaMin: 0
  aaMax: 0
  sampler: null
  filter: box
scene:
  - type: pinhole
    values:
      name: cam
      eye: { x: 0, y: 1, z: 5 }
      target: { x: 0, y: 0, z: 0 }
      up: { x: 0, y: 1, z: 0 }
      fov: 45
      aspect: 1

  - type: instance
    values:
      name: floor_inst
      geometry: floor
      shaders: [gray]
"#,
    )
    .expect("write main");

    let mut api = ITraceAPI::new();
    assert!(
        api.include_with_base(None, main_path.to_str().unwrap()),
        "expected include_with_base to parse .itr"
    );

    // Build scene lists and apply options.
    api.render(None);

    let (w, h) = api.scene.resolution();
    assert_eq!((w, h), (16, 12));
    assert!(api.scene.camera().is_some());
    assert!(
        !api.scene.instances().is_empty() || !api.scene.infinite_instances().is_empty(),
        "expected at least one instance"
    );
}

#[test]
fn itr_yaml_supports_typed_arrays_for_hair_and_particles() {
    let root = temp_root_dir();
    fs::create_dir_all(&root).expect("mkdir root");

    let main_path = root.join("arrays.itr");
    fs::write(
        &main_path,
        r#"
name: arrays
image:
  resolutionX: 8
  resolutionY: 6
  aaMin: 0
  aaMax: 0
  sampler: null
  filter: box
scene:
  - type: diffuse_shader
    values:
      name: gray
      color: { r: 0.5, g: 0.5, b: 0.5 }

  - type: hair
    values:
      name: hair0
      segments: 1
      points:
        interp: vertex
        data: [0, 0, 0, 0, 1, 0]
      widths:
        interp: vertex
        data: [0.05, 0.02]

  - type: particle_surface
    values:
      name: p0
      radius: 0.1
      num: 2
      particles:
        interp: vertex
        data: [[0, 0, 0], [1, 0, 0]]

  - type: instance
    values:
      name: hair0_inst
      geometry: hair0
      shaders: [gray]
"#,
    )
    .expect("write arrays.itr");

    let mut api = ITraceAPI::new();
    assert!(
        api.include_with_base(None, main_path.to_str().unwrap()),
        "expected .itr with typed arrays to parse"
    );

    api.render(None);
    assert!(api.scene.camera().is_none(), "no camera expected in this test");
    assert!(
        !api.scene.instances().is_empty() || !api.scene.infinite_instances().is_empty(),
        "expected at least one instance (hair0_inst)"
    );
}
