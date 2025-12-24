use crate::core::{PhotonStore, ShadingState};

/// Interface for caustic photon maps.
pub trait CausticPhotonMapInterface: PhotonStore + Send + Sync {
    fn get_samples(&self, state: &mut ShadingState);
}