use crate::core::options::Options;

/// Defines ordering for bucket-based rendering.
pub trait BucketOrder: Send + Sync {
    /// Generate an ordering of bucket (x, y) indices for a grid of buckets.
    fn get_bucket_sequence(&self, buckets_x: i32, buckets_y: i32, options: &Options) -> Vec<(i32, i32)>;
}
