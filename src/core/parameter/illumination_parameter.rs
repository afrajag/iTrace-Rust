/// Simple container for caustics/illumination counts and map name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IlluminationParameter {
    pub emit: i32,
    pub map: String,
    pub gather: i32,
    pub radius: f32,
}
