// Aggregated re-exports of built-in plugins to mirror the Java packaging.
pub use crate::core::camera::{PinholeLens, ThinLens};
pub use crate::core::shader::{DiffuseShader, PhongShader, ShinyDiffuseShader, MirrorShader, GlassShader};
pub use crate::core::light::{PointLight, IBLLight};
pub use crate::core::modifier::{BumpModifier, NormalMapModifier};
pub use crate::core::primitive::{BoxShape, PlaneShape, SphereShape, CylinderShape};
pub use crate::core::image_sampler::NullSampler;
pub use crate::core::filter::{BoxFilter, TriangleFilter, GaussianFilter, MitchellFilter, LanczosFilter, SincFilter, CatmullRomFilter, BlackmanHarrisFilter, CubicBSplineFilter, Filter};
