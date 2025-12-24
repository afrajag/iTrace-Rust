pub mod global_illumination_parameter;
pub mod disabled_gi_parameter;
pub mod ambient_occlusion_gi_parameter;
pub mod fake_gi_parameter;
pub mod instant_gi_parameter;
pub mod irr_cache_gi_parameter;
pub mod path_tracing_gi_parameter;

pub use global_illumination_parameter::GlobalIlluminationParameter;
pub use disabled_gi_parameter::DisabledGIParameter;
pub use ambient_occlusion_gi_parameter::AmbientOcclusionGIParameter;
pub use fake_gi_parameter::FakeGIParameter;
pub use instant_gi_parameter::InstantGIParameter;
pub use irr_cache_gi_parameter::IrrCacheGIParameter;
pub use path_tracing_gi_parameter::PathTracingGIParameter;
