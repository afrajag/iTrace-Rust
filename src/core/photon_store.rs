use crate::core::{Options, ShadingState};
use crate::image::Color;
use crate::math::{BoundingBox, Vector3};
use std::any::Any;

/// Describes an object that can store photons.
pub trait PhotonStore: Send + Sync {
    fn as_any(&self) -> &dyn Any;

    /// Number of photons to emit.
    fn num_emit(&self) -> i32;

    /// Initialize for the specified scene bounds.
    fn prepare(&mut self, options: &mut Options, scene_bounds: &BoundingBox);

    /// Store a photon hit.
    fn store(&mut self, state: &ShadingState, dir: &Vector3, power: &Color, diffuse: &Color);

    /// Create an empty store with the same configuration as `self`.
    ///
    /// Used to implement lock-free photon tracing by giving each worker thread its own store.
    fn clone_empty(&self) -> Box<dyn PhotonStore>;

    /// Merge `other` into `self`.
    ///
    /// `other` will be the result of tracing photons in a worker thread.
    fn merge_from(&mut self, other: &dyn PhotonStore);

    /// Finalize after storage (balancing, preprocessing, etc.).
    fn init(&mut self);

    /// Allow diffuse bounces?
    fn allow_diffuse_bounced(&self) -> bool;

    /// Allow specular reflection bounces?
    fn allow_reflection_bounced(&self) -> bool;

    /// Allow refraction bounces?
    fn allow_refraction_bounced(&self) -> bool;
}