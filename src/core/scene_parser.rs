use crate::itrace_api::ITraceAPI;

/// Trait for scene file parsers; mirrors the Java `SceneParser` interface.
pub trait SceneParser: Send {
    /// Parse the given file into the provided API instance.
    fn parse(&self, filename: &str, api: &mut ITraceAPI) -> bool;
}
