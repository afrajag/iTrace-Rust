use crate::core::{PhotonStore};
use crate::image::Color;
use crate::math::{Point3, Vector3};

/// Interface for global photon maps (diffuse radiance lookup).
pub trait GlobalPhotonMapInterface: PhotonStore + Send + Sync {
    fn get_radiance(&self, p: &Point3, n: &Vector3) -> Color;
}