use crate::core::options::Options;
use super::{BucketOrder, RowBucketOrder};

pub struct RandomBucketOrder;

impl BucketOrder for RandomBucketOrder {
    fn get_bucket_sequence(&self, bx: i32, by: i32, _options: &Options) -> Vec<(i32, i32)> {
        let mut seq = RowBucketOrder.get_bucket_sequence(bx, by, _options);

        let mut seed: u64 = 2_463_534_242;
        let len = seq.len();
        for _ in 0..(len * 2) {
            seed = xorshift(seed);
            let src = (seed as i64).rem_euclid(len as i64) as usize;
            seed = xorshift(seed);
            let dst = (seed as i64).rem_euclid(len as i64) as usize;
            seq.swap(src, dst);
        }
        seq
    }
}

fn xorshift(mut y: u64) -> u64 {
    y ^= y << 13;
    y ^= y >> 17;
    y ^= y << 5;
    y
}
