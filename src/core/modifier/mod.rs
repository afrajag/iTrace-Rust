use crate::core::RenderObject;
use crate::core::ShadingState;

/// Surface modifiers that adjust the shading state.
pub trait Modifier: RenderObject + Send + Sync {
    fn modify(&self, state: &mut ShadingState);
}

pub mod bump_mapping_modifier;
pub mod normal_map_modifier;

pub use bump_mapping_modifier::BumpModifier;
pub use normal_map_modifier::NormalMapModifier;
