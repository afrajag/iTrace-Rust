use super::illumination_parameter::IlluminationParameter;

/// Constants for photon mapping options and a container for caustics parameters.
pub struct PhotonParameter;

impl PhotonParameter {
    pub const PARAM_CAUSTICS: &'static str = "caustics";
    pub const PARAM_CAUSTICS_EMIT: &'static str = "caustics.emit";
    pub const PARAM_CAUSTICS_GATHER: &'static str = "caustics.gather";
    pub const PARAM_CAUSTICS_RADIUS: &'static str = "caustics.radius";
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhotonSettings {
    pub caustics: IlluminationParameter,
}
