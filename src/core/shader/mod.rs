use crate::core::RenderObject;
use crate::image::Color;
use crate::core::ShadingState;

/// Shaders compute radiance and photon scattering for a shading state.
pub trait Shader: RenderObject + Send + Sync {
    fn get_radiance(&self, state: &mut ShadingState) -> Color;
    fn scatter_photon(&self, state: &mut ShadingState, power: &Color);
}

pub mod diffuse_shader;
pub mod phong_shader;
pub mod shiny_diffuse_shader;
pub mod mirror_shader;
pub mod glass_shader;
pub mod wireframe_shader;
pub mod anisotropic_ward_shader;
pub mod ambient_occlusion_shader;
pub mod constant_shader;
pub mod simple_shader;
pub mod quick_gray_shader;
pub mod id_shader;
pub mod prim_id_shader;
pub mod normal_shader;
pub mod uv_shader;
pub mod textured_diffuse_shader;
pub mod textured_phong_shader;
pub mod textured_shiny_diffuse_shader;
pub mod textured_ward_shader;
pub mod textured_ambient_occlusion_shader;
pub mod uber_shader;
pub mod view_caustics_shader;
pub mod view_global_photons_shader;
pub mod view_irradiance_shader;

pub use diffuse_shader::DiffuseShader;
pub use phong_shader::PhongShader;
pub use shiny_diffuse_shader::ShinyDiffuseShader;
pub use mirror_shader::MirrorShader;
pub use glass_shader::GlassShader;
pub use wireframe_shader::WireframeShader;
pub use anisotropic_ward_shader::AnisotropicWardShader;
pub use ambient_occlusion_shader::AmbientOcclusionShader;
pub use constant_shader::ConstantShader;
pub use simple_shader::SimpleShader;
pub use quick_gray_shader::QuickGrayShader;
pub use id_shader::IDShader;
pub use prim_id_shader::PrimIDShader;
pub use normal_shader::NormalShader;
pub use uv_shader::UVShader;
pub use textured_diffuse_shader::TexturedDiffuseShader;
pub use textured_phong_shader::TexturedPhongShader;
pub use textured_shiny_diffuse_shader::TexturedShinyDiffuseShader;
pub use textured_ward_shader::TexturedWardShader;
pub use textured_ambient_occlusion_shader::TexturedAmbientOcclusionShader;
pub use uber_shader::UberShader;
pub use view_caustics_shader::ViewCausticsShader;
pub use view_global_photons_shader::ViewGlobalPhotonsShader;
pub use view_irradiance_shader::ViewIrradianceShader;
