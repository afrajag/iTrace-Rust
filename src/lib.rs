//! Rust port of the iTrace renderer.
//! Currently work-in-progress: starting with math primitives.

pub mod math;
pub mod image;
pub mod core;
pub mod system;
pub mod util;
pub mod plugin_registry;
pub mod itrace_api;
pub mod render_object_map;
pub mod parser;
// Parameters are exposed via core::parameter; no top-level module.

pub use itrace_api::ITraceAPI;
pub use render_object_map::RenderObjectMap;
