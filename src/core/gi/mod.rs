use crate::core::{Options, Scene, ShadingState};
use crate::image::Color;

/// Global illumination engines compute indirect illumination and optional radiance probes.
pub trait GIEngine: Send + Sync {
    /// Optional approximation of global radiance (photon maps, caches, etc.).
    fn get_global_radiance(&self, state: &ShadingState) -> Color;

    /// Initialize the engine before rendering begins.
    fn init(&mut self, options: &mut Options, scene: &Scene) -> bool;

    /// Indirect diffuse irradiance at the given shading point.
    fn get_irradiance(&self, state: &ShadingState, diffuse_reflectance: &Color) -> Color;
}

pub mod ambient_occlusion_gi_engine;
pub mod fake_gi_engine;
pub mod instant_gi;
pub mod irradiance_cache_gi_engine;
pub mod path_tracing_gi_engine;

pub use ambient_occlusion_gi_engine::AmbientOcclusionGIEngine;
pub use fake_gi_engine::FakeGIEngine;
pub use instant_gi::InstantGI;
pub use irradiance_cache_gi_engine::IrradianceCacheGIEngine;
pub use path_tracing_gi_engine::PathTracingGIEngine;
