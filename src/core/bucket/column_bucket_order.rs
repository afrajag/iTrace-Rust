use crate::core::options::Options;
use super::BucketOrder;

pub struct ColumnBucketOrder;

impl BucketOrder for ColumnBucketOrder {
    fn get_bucket_sequence(&self, bx: i32, by: i32, _options: &Options) -> Vec<(i32, i32)> {
        let mut seq = Vec::with_capacity((bx * by) as usize);
        for i in 0..(bx * by) {
            let x = i / by;
            let mut y = i % by;
            if x & 1 == 1 {
                y = by - 1 - y;
            }
            seq.push((x, y));
        }
        seq
    }
}
