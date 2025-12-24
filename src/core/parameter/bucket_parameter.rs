/// Constants for bucket rendering options, mirroring the Java BucketParameter names.
pub struct BucketParameter;

impl BucketParameter {
    pub const PARAM_BUCKET_SIZE: &'static str = "bucket.size";
    pub const PARAM_BUCKET_ORDER: &'static str = "bucket.order";
    pub const ORDER_COLUMN: &'static str = "column";
    pub const ORDER_DIAGONAL: &'static str = "diagonal";
    pub const ORDER_HILBERT: &'static str = "hilbert";
    pub const ORDER_SPIRAL: &'static str = "spiral";
    pub const ORDER_RANDOM: &'static str = "random";
    pub const ORDER_ROW: &'static str = "row";
}
