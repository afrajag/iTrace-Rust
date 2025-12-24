use itrace::core::parameter::shader::*;
use itrace::image::Color;

#[test]
fn diffuse_defaults_match_java() {
    let p = DiffuseShaderParameter::new("d");
    assert_eq!(p.texture, "");
    assert_eq!(p.diffuse, Color::WHITE);
}

#[test]
fn phong_defaults_match_java() {
    let p = PhongShaderParameter::new("p");
    assert_eq!(p.texture, "");
    assert_eq!(p.diffuse, Color::GRAY);
    assert_eq!(p.specular, Color::GRAY);
    assert_eq!(p.power, 20.0);
    assert_eq!(p.samples, 4);
}

#[test]
fn glass_defaults_match_java() {
    let p = GlassShaderParameter::new("g");
    assert!((p.eta - 1.3).abs() < 1e-6);
    assert_eq!(p.color, Color::WHITE);
    assert_eq!(p.absorption_distance, 0.0);
    assert_eq!(p.absorption_color, Color::GRAY);
}

#[test]
fn ambient_occlusion_defaults_match_java() {
    let p = AmbientOcclusionShaderParameter::new("ao");
    assert_eq!(p.texture, "");
    assert_eq!(p.bright, Color::WHITE);
    assert_eq!(p.dark, Color::BLACK);
    assert_eq!(p.samples, 32);
    assert!(p.max_dist.is_infinite());
}
