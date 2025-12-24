use crate::core::options::Options;
use super::BucketOrder;

pub struct HilbertBucketOrder;

impl BucketOrder for HilbertBucketOrder {
    fn get_bucket_sequence(&self, bx: i32, by: i32, _options: &Options) -> Vec<(i32, i32)> {
        let mut seq = Vec::with_capacity((bx * by) as usize);
        let mut hi: i32 = 0;
        let mut hn: i32 = 0;
        while (((1 << hn) < bx) || ((1 << hn) < by)) && hn < 16 {
            hn += 1;
        }
        let h_n: i32 = 1 << (2 * hn);
        let n = bx * by;
        for _ in 0..n {
            let (mut hx, mut hy);
            loop {
                let mut s: i32 = hi;
                let sr = (s >> 1) & 0x5555_5555;
                let mut cs = ((s & 0x5555_5555) + sr) ^ 0x5555_5555;
                cs ^= cs >> 2;
                cs ^= cs >> 4;
                cs ^= cs >> 8;
                cs ^= cs >> 16;
                let swap = cs & 0x5555_5555;
                let comp = (cs >> 1) & 0x5555_5555;
                let mut t = (s & swap) ^ comp;
                s = s ^ sr ^ t ^ (t << 1);
                s &= (1 << (2 * hn)) - 1;
                t = (s ^ (s >> 1)) & 0x2222_2222;
                s ^= t ^ (t << 1);
                t = (s ^ (s >> 2)) & 0x0C0C_0C0C;
                s ^= t ^ (t << 2);
                t = (s ^ (s >> 4)) & 0x00F0_00F0;
                s ^= t ^ (t << 4);
                t = (s ^ (s >> 8)) & 0x0000_FF00;
                s ^= t ^ (t << 8);
                hx = s >> 16;
                hy = s & 0xFFFF;
                hi += 1;
                if (hx < bx && hy < by && hx >= 0 && hy >= 0) || hi >= h_n {
                    break;
                }
            }
            seq.push((hx, hy));
        }
        seq
    }
}
