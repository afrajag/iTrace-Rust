use itrace::core::parameter::ShaderParameter;

#[test]
fn shader_type_constants_match_java() {
    assert_eq!(ShaderParameter::TYPE_AMBIENT_OCCLUSION, "ambient_occlusion");
    assert_eq!(ShaderParameter::TYPE_TEXTURED_AMBIENT_OCCLUSION, "textured_ambient_occlusion");
    assert_eq!(ShaderParameter::TYPE_CONSTANT, "constant");
    assert_eq!(ShaderParameter::TYPE_DIFFUSE, "diffuse");
    assert_eq!(ShaderParameter::TYPE_TEXTURED_DIFFUSE, "textured_diffuse");
    assert_eq!(ShaderParameter::TYPE_GLASS, "glass");
    assert_eq!(ShaderParameter::TYPE_MIRROR, "mirror");
    assert_eq!(ShaderParameter::TYPE_PHONG, "phong");
    assert_eq!(ShaderParameter::TYPE_TEXTURED_PHONG, "textured_phong");
    assert_eq!(ShaderParameter::TYPE_SHINY_DIFFUSE, "shiny_diffuse");
    assert_eq!(ShaderParameter::TYPE_TEXTURED_SHINY_DIFFUSE, "textured_shiny_diffuse");
    assert_eq!(ShaderParameter::TYPE_UBER, "uber");
    assert_eq!(ShaderParameter::TYPE_WARD, "ward");
    assert_eq!(ShaderParameter::TYPE_TEXTURED_WARD, "textured_ward");
    assert_eq!(ShaderParameter::TYPE_SHOW_INSTANCE_ID, "show_instance_id");
    assert_eq!(ShaderParameter::TYPE_VIEW_CAUSTICS, "view_caustics");
    assert_eq!(ShaderParameter::TYPE_VIEW_IRRADIANCE, "view_irradiance");
    assert_eq!(ShaderParameter::TYPE_VIEW_GLOBAL, "view_global");
    assert_eq!(ShaderParameter::TYPE_NONE, "none");
}
