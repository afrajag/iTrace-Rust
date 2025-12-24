use crate::core::options::Options;
use super::BucketOrder;

pub struct RowBucketOrder;

impl BucketOrder for RowBucketOrder {
    fn get_bucket_sequence(&self, bx: i32, by: i32, _options: &Options) -> Vec<(i32, i32)> {
        let mut seq = Vec::with_capacity((bx * by) as usize);
        for i in 0..(bx * by) {
            let mut x = i % bx;
            let y = i / bx;
            if y & 1 == 1 {
                x = bx - 1 - x;
            }
            seq.push((x, y));
        }
        seq
    }
}
