use itrace::core::parameter::light::{
    CornellBoxLightParameter,
    DirectionalLightParameter,
    ImageBasedLightParameter,
    LightParameter,
    PointLightParameter,
    SphereLightParameter,
    SunSkyLightParameter,
    TriangleMeshLightParameter,
};
use itrace::image::Color;
use itrace::math::{Point3, Vector3};

#[test]
fn light_parameter_constants_match_java() {
    assert_eq!(LightParameter::PARAM_RADIANCE, "radiance");
    assert_eq!(LightParameter::PARAM_SAMPLES, "samples");
    assert_eq!(LightParameter::TYPE_CORNELL_BOX, "cornell_box");
    assert_eq!(LightParameter::TYPE_DIRECTIONAL, "directional");
    assert_eq!(LightParameter::TYPE_IMAGE_BASED, "ibl");
    assert_eq!(LightParameter::TYPE_POINTLIGHT, "point");
    assert_eq!(LightParameter::TYPE_SPHERE, "sphere");
    assert_eq!(LightParameter::TYPE_SUNSKY, "sunsky");
    assert_eq!(LightParameter::TYPE_TRIANGLE_MESH, "triangle_mesh");
}

#[test]
fn point_light_defaults_follow_java_constructor() {
    let p = PointLightParameter::new(None);
    assert_eq!(p.name, "pointlight0");
    assert_eq!(p.center, Point3::new(0.0, 0.0, 0.0));
    assert_eq!(p.power, Color::WHITE);
}

#[test]
fn directional_light_defaults_follow_java_constructor() {
    let d = DirectionalLightParameter::new(None);
    assert_eq!(d.name, "directional0");
    assert_eq!(d.source, Point3::new(0.0, 0.0, 0.0));
    assert_eq!(d.direction, Vector3::new(0.0, 0.0, -1.0));
    assert_eq!(d.radius, 0.0);
    assert_eq!(d.radiance, Color::WHITE);
}

#[test]
fn sphere_light_defaults_follow_java_constructor() {
    let s = SphereLightParameter::new(None);
    assert_eq!(s.name, "spherelight0");
    assert_eq!(s.radiance, Color::WHITE);
    assert_eq!(s.samples, 16);
    assert_eq!(s.center, Point3::new(0.0, 0.0, 0.0));
    assert_eq!(s.radius, 1.0);
}

#[test]
fn image_based_light_defaults_follow_java_constructor() {
    let i = ImageBasedLightParameter::new(None);
    assert_eq!(i.name, "ibl0");
    assert_eq!(i.texture, "");
    assert_eq!(i.center, Vector3::new(0.0, 0.0, 0.0));
    assert_eq!(i.up, Vector3::new(0.0, 1.0, 0.0));
    assert!(!i.fixed);
    assert_eq!(i.samples, 32);
    assert_eq!(i.low_samples, 0);
}

#[test]
fn cornell_box_light_defaults_follow_java_constructor() {
    let c = CornellBoxLightParameter::new(None);
    assert_eq!(c.name, "cornellbox0");
    assert_eq!(c.samples, 16);
    assert_eq!(c.min, Point3::new(-1.0, -1.0, -1.0));
    assert_eq!(c.max, Point3::new(1.0, 1.0, 1.0));
    assert_eq!(c.left, Color::RED);
    assert_eq!(c.right, Color::GREEN);
    assert_eq!(c.top, Color::WHITE);
    assert_eq!(c.bottom, Color::WHITE);
    assert_eq!(c.back, Color::WHITE);
    assert_eq!(c.radiance, Color::WHITE);
}

#[test]
fn triangle_mesh_light_defaults_follow_java_constructor() {
    let t = TriangleMeshLightParameter::new(None);
    assert_eq!(t.name, "meshlight0");
    assert_eq!(t.samples, 16);
    assert_eq!(t.radiance, Color::WHITE);
    assert!(t.points.is_empty());
    assert!(t.triangles.is_empty());
}

#[test]
fn sun_sky_light_defaults_follow_java_constructor() {
    let s = SunSkyLightParameter::new(None);
    assert_eq!(s.name, "sunsky0");
    assert_eq!(s.up, Vector3::new(0.0, 1.0, 0.0));
    assert_eq!(s.east, Vector3::new(1.0, 0.0, 0.0));
    assert_eq!(s.sun_direction, Vector3::new(0.0, 1.0, 0.0));
    assert_eq!(s.turbidity, 4.0);
    assert_eq!(s.samples, 64);
    assert!(!s.extend_sky);
    assert!(s.ground_color.is_none());
}
