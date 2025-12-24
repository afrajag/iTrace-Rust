use crate::core::options::Options;
use super::BucketOrder;

pub struct InvertedBucketOrder {
    inner: Box<dyn BucketOrder>,
}

impl InvertedBucketOrder {
    pub fn new(inner: Box<dyn BucketOrder>) -> Self {
        Self { inner }
    }
}

impl BucketOrder for InvertedBucketOrder {
    fn get_bucket_sequence(&self, bx: i32, by: i32, options: &Options) -> Vec<(i32, i32)> {
        let mut coords = self.inner.get_bucket_sequence(bx, by, options);
        coords.reverse();
        coords
    }
}
