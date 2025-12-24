/// Trace depth option keys matching the Java TraceDepthsParameter.
pub struct TraceDepthsParameter;

impl TraceDepthsParameter {
    pub const PARAM_DEPTHS_DIFFUSE: &'static str = "depths.diffuse";
    pub const PARAM_DEPTHS_REFLECTION: &'static str = "depths.reflection";
    pub const PARAM_DEPTHS_REFRACTION: &'static str = "depths.refraction";
}
