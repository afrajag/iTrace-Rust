use crate::core::options::Options;
use super::BucketOrder;

pub struct DiagonalBucketOrder;

impl BucketOrder for DiagonalBucketOrder {
    fn get_bucket_sequence(&self, bx: i32, by: i32, _options: &Options) -> Vec<(i32, i32)> {
        let mut seq = Vec::with_capacity((bx * by) as usize);
        let mut x = 0;
        let mut y = 0;
        let mut nx = 1;
        let mut ny = 0;
        for _ in 0..(bx * by) {
            seq.push((x, y));
            loop {
                if y == ny {
                    y = 0;
                    x = nx;
                    ny += 1;
                    nx += 1;
                } else {
                    x -= 1;
                    y += 1;
                }
                if (y < by && x < bx) || seq.len() == (bx * by) as usize {
                    break;
                }
            }
        }
        seq
    }
}
