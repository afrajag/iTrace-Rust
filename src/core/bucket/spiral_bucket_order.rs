use crate::core::options::Options;
use super::BucketOrder;

pub struct SpiralBucketOrder;

impl BucketOrder for SpiralBucketOrder {
    fn get_bucket_sequence(&self, bx: i32, by: i32, _options: &Options) -> Vec<(i32, i32)> {
        let mut seq = Vec::with_capacity((bx * by) as usize);
        for i in 0..(bx * by) {
            let center = (bx.min(by) - 1) / 2;
            let mut nx = bx;
            let mut ny = by;
            while i < (nx * ny) {
                nx -= 1;
                ny -= 1;
            }
            let nxny = nx * ny;
            let minnxny = nx.min(ny);
            let (bx_i, by_i) = if minnxny & 1 == 1 {
                if i <= (nxny + ny) {
                    (nx - minnxny / 2, -minnxny / 2 + i - nxny)
                } else {
                    (nx - minnxny / 2 - (i - (nxny + ny)), ny - minnxny / 2)
                }
            } else {
                if i <= (nxny + ny) {
                    (-minnxny / 2, ny - minnxny / 2 - (i - nxny))
                } else {
                    (-minnxny / 2 + (i - (nxny + ny)), -minnxny / 2)
                }
            };
            seq.push((bx_i + center, by_i + center));
        }
        seq
    }
}
