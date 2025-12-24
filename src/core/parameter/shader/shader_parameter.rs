/// Shader type identifiers mirroring Java's ShaderParameter constants.
pub struct ShaderParameter;

impl ShaderParameter {
    pub const TYPE_AMBIENT_OCCLUSION: &'static str = "ambient_occlusion";
    pub const TYPE_TEXTURED_AMBIENT_OCCLUSION: &'static str = "textured_ambient_occlusion";
    pub const TYPE_CONSTANT: &'static str = "constant";
    pub const TYPE_DIFFUSE: &'static str = "diffuse";
    pub const TYPE_TEXTURED_DIFFUSE: &'static str = "textured_diffuse";
    pub const TYPE_GLASS: &'static str = "glass";
    pub const TYPE_MIRROR: &'static str = "mirror";
    pub const TYPE_PHONG: &'static str = "phong";
    pub const TYPE_TEXTURED_PHONG: &'static str = "textured_phong";
    pub const TYPE_SHINY_DIFFUSE: &'static str = "shiny_diffuse";
    pub const TYPE_TEXTURED_SHINY_DIFFUSE: &'static str = "textured_shiny_diffuse";
    pub const TYPE_UBER: &'static str = "uber";
    pub const TYPE_WARD: &'static str = "ward";
    pub const TYPE_TEXTURED_WARD: &'static str = "textured_ward";
    pub const TYPE_SHOW_INSTANCE_ID: &'static str = "show_instance_id";
    pub const TYPE_VIEW_CAUSTICS: &'static str = "view_caustics";
    pub const TYPE_VIEW_IRRADIANCE: &'static str = "view_irradiance";
    pub const TYPE_VIEW_GLOBAL: &'static str = "view_global";
    pub const TYPE_NONE: &'static str = "none";
}
