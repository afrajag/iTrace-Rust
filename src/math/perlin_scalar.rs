use super::{point2::Point2, point3::Point3, vector3::Vector3};

// Noise function from Ken Perlin adapted from the iTrace Java implementation.
#[allow(clippy::unreadable_literal)]
const P: [i32; 512] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30, 69, 142,
    8, 99, 37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219, 203,
    117, 35, 11, 32, 57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175, 74,
    165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229, 122, 60, 211, 133, 230, 220,
    105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161, 1, 216, 80, 73, 209, 76, 132,
    187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86, 164, 100, 109, 198, 173, 186, 3,
    64, 52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82, 85, 212, 207, 206, 59, 227,
    47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213, 119, 248, 152, 2, 44, 154, 163, 70, 221,
    153, 101, 155, 167, 43, 172, 9, 129, 22, 39, 253, 19, 98, 108, 110, 79, 113, 224, 232, 178, 185,
    112, 104, 218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191, 179, 162, 241, 81, 51,
    145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184, 84, 204, 176, 115, 121,
    50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141, 128, 195, 78,
    66, 215, 61, 156, 180, 151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225,
    140, 36, 103, 30, 69, 142, 8, 99, 37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26,
    197, 62, 94, 252, 219, 203, 117, 35, 11, 32, 57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125,
    136, 171, 168, 68, 175, 74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229,
    122, 60, 211, 133, 230, 220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161,
    1, 216, 80, 73, 209, 76, 132, 187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86, 164,
    100, 109, 198, 173, 186, 3, 64, 52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82,
    85, 212, 207, 206, 59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213, 119, 248, 152,
    2, 44, 154, 163, 70, 221, 153, 101, 155, 167, 43, 172, 9, 129, 22, 39, 253, 19, 98, 108, 110, 79,
    113, 224, 232, 178, 185, 112, 104, 218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191,
    179, 162, 241, 81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184,
    84, 204, 176, 115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72,
    243, 141, 128, 195, 78, 66, 215, 61, 156, 180,
];

const G1: [f32; 2] = [-1.0, 1.0];
const G2: [[f32; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
const G3: [[f32; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [0.0, -1.0, -1.0],
];
const G4: [[f32; 4]; 32] = [
    [-1.0, -1.0, -1.0, 0.0],
    [-1.0, -1.0, 1.0, 0.0],
    [-1.0, 1.0, -1.0, 0.0],
    [-1.0, 1.0, 1.0, 0.0],
    [1.0, -1.0, -1.0, 0.0],
    [1.0, -1.0, 1.0, 0.0],
    [1.0, 1.0, -1.0, 0.0],
    [1.0, 1.0, 1.0, 0.0],
    [-1.0, -1.0, 0.0, -1.0],
    [-1.0, 1.0, 0.0, -1.0],
    [1.0, -1.0, 0.0, -1.0],
    [1.0, 1.0, 0.0, -1.0],
    [-1.0, -1.0, 0.0, 1.0],
    [-1.0, 1.0, 0.0, 1.0],
    [1.0, -1.0, 0.0, 1.0],
    [1.0, 1.0, 0.0, 1.0],
    [-1.0, 0.0, -1.0, -1.0],
    [1.0, 0.0, -1.0, -1.0],
    [-1.0, 0.0, -1.0, 1.0],
    [1.0, 0.0, -1.0, 1.0],
    [-1.0, 0.0, 1.0, -1.0],
    [1.0, 0.0, 1.0, -1.0],
    [-1.0, 0.0, 1.0, 1.0],
    [1.0, 0.0, 1.0, 1.0],
    [0.0, -1.0, -1.0, -1.0],
    [0.0, -1.0, -1.0, 1.0],
    [0.0, -1.0, 1.0, -1.0],
    [0.0, -1.0, 1.0, 1.0],
    [0.0, 1.0, -1.0, -1.0],
    [0.0, 1.0, -1.0, 1.0],
    [0.0, 1.0, 1.0, -1.0],
    [0.0, 1.0, 1.0, 1.0],
];

pub fn snoise_1d(x: f32) -> f32 {
    let xf = x.floor() as i32;
    let x = x - xf as f32;
    let u = fade(x);
    let a = P[(xf & 255) as usize];
    let b = P[((xf + 1) & 255) as usize];
    lerp(u, grad1(P[a as usize], x), grad1(P[b as usize], x - 1.0))
}

pub fn snoise_2d(x: f32, y: f32) -> f32 {
    let xf = x.floor() as i32;
    let yf = y.floor() as i32;
    let x = x - xf as f32;
    let y = y - yf as f32;
    let u = fade(x);
    let v = fade(y);
    let a = P[(xf & 255) as usize] + yf;
    let b = P[((xf + 1) & 255) as usize] + yf;
    lerp(
        v,
        lerp(u, grad2(P[a as usize], x, y), grad2(P[(b) as usize], x - 1.0, y)),
        lerp(u, grad2(P[(a + 1) as usize], x, y - 1.0), grad2(P[(b + 1) as usize], x - 1.0, y - 1.0)),
    )
}

pub fn snoise_3d(x: f32, y: f32, z: f32) -> f32 {
    let xf = x.floor() as i32;
    let yf = y.floor() as i32;
    let zf = z.floor() as i32;
    let x = x - xf as f32;
    let y = y - yf as f32;
    let z = z - zf as f32;
    let u = fade(x);
    let v = fade(y);
    let w = fade(z);
    let a = P[(xf & 255) as usize] + yf;
    let aa = P[(a & 255) as usize] + zf;
    let ab = P[((a + 1) & 255) as usize] + zf;
    let b = P[((xf + 1) & 255) as usize] + yf;
    let ba = P[(b & 255) as usize] + zf;
    let bb = P[((b + 1) & 255) as usize] + zf;
    lerp(
        w,
        lerp(
            v,
            lerp(u, grad3(P[aa as usize], x, y, z), grad3(P[ba as usize], x - 1.0, y, z)),
            lerp(u, grad3(P[ab as usize], x, y - 1.0, z), grad3(P[bb as usize], x - 1.0, y - 1.0, z)),
        ),
        lerp(
            v,
            lerp(u, grad3(P[(aa + 1) as usize], x, y, z - 1.0), grad3(P[(ba + 1) as usize], x - 1.0, y, z - 1.0)),
            lerp(
                u,
                grad3(P[(ab + 1) as usize], x, y - 1.0, z - 1.0),
                grad3(P[(bb + 1) as usize], x - 1.0, y - 1.0, z - 1.0),
            ),
        ),
    )
}

pub fn snoise_4d(x: f32, y: f32, z: f32, w: f32) -> f32 {
    let xf = x.floor() as i32;
    let yf = y.floor() as i32;
    let zf = z.floor() as i32;
    let wf = w.floor() as i32;
    let x = x - xf as f32;
    let y = y - yf as f32;
    let z = z - zf as f32;
    let w = w - wf as f32;
    let u = fade(x);
    let v = fade(y);
    let t = fade(z);
    let s = fade(w);
    let a = P[(xf & 255) as usize] + yf;
    let aa = P[(a & 255) as usize] + zf;
    let ab = P[((a + 1) & 255) as usize] + zf;
    let b = P[((xf + 1) & 255) as usize] + yf;
    let ba = P[(b & 255) as usize] + zf;
    let bb = P[((b + 1) & 255) as usize] + zf;

    let aaa = P[(aa & 255) as usize] + wf;
    let aab = P[((aa + 1) & 255) as usize] + wf;
    let aba = P[(ab & 255) as usize] + wf;
    let abb = P[((ab + 1) & 255) as usize] + wf;
    let baa = P[(ba & 255) as usize] + wf;
    let bab = P[((ba + 1) & 255) as usize] + wf;
    let bba = P[(bb & 255) as usize] + wf;
    let bbb = P[((bb + 1) & 255) as usize] + wf;

    lerp(
        s,
        lerp(
            t,
            lerp(
                v,
                lerp(u, grad4(P[aaa as usize], x, y, z, w), grad4(P[baa as usize], x - 1.0, y, z, w)),
                lerp(u, grad4(P[aba as usize], x, y - 1.0, z, w), grad4(P[bba as usize], x - 1.0, y - 1.0, z, w)),
            ),
            lerp(
                v,
                lerp(u, grad4(P[aab as usize], x, y, z - 1.0, w), grad4(P[bab as usize], x - 1.0, y, z - 1.0, w)),
                lerp(u, grad4(P[abb as usize], x, y - 1.0, z - 1.0, w), grad4(P[bbb as usize], x - 1.0, y - 1.0, z - 1.0, w)),
            ),
        ),
        lerp(
            t,
            lerp(
                v,
                lerp(u, grad4(P[(aaa + 1) as usize], x, y, z, w - 1.0), grad4(P[(baa + 1) as usize], x - 1.0, y, z, w - 1.0)),
                lerp(
                    u,
                    grad4(P[(aba + 1) as usize], x, y - 1.0, z, w - 1.0),
                    grad4(P[(bba + 1) as usize], x - 1.0, y - 1.0, z, w - 1.0),
                ),
            ),
            lerp(
                v,
                lerp(
                    u,
                    grad4(P[(aab + 1) as usize], x, y, z - 1.0, w - 1.0),
                    grad4(P[(bab + 1) as usize], x - 1.0, y, z - 1.0, w - 1.0),
                ),
                lerp(
                    u,
                    grad4(P[(abb + 1) as usize], x, y - 1.0, z - 1.0, w - 1.0),
                    grad4(P[(bbb + 1) as usize], x - 1.0, y - 1.0, z - 1.0, w - 1.0),
                ),
            ),
        ),
    )
}

pub fn snoise(p: &Point3) -> f32 {
    snoise_3d(p.x, p.y, p.z)
}

pub fn snoise_t(p: &Point3, t: f32) -> f32 {
    snoise_4d(p.x, p.y, p.z, t)
}

pub fn snoise_2(p: &Point2) -> f32 {
    snoise_2d(p.x, p.y)
}

pub fn noise_1d(x: f32) -> f32 {
    0.5 + 0.5 * snoise_1d(x)
}

pub fn noise_2d(x: f32, y: f32) -> f32 {
    0.5 + 0.5 * snoise_2d(x, y)
}

pub fn noise_3d(x: f32, y: f32, z: f32) -> f32 {
    0.5 + 0.5 * snoise_3d(x, y, z)
}

pub fn noise_4d(x: f32, y: f32, z: f32, t: f32) -> f32 {
    0.5 + 0.5 * snoise_4d(x, y, z, t)
}

pub fn noise_p2(p: &Point2) -> f32 {
    0.5 + 0.5 * snoise_2d(p.x, p.y)
}

pub fn noise_p3(p: &Point3) -> f32 {
    0.5 + 0.5 * snoise_3d(p.x, p.y, p.z)
}

pub fn noise_p3t(p: &Point3, t: f32) -> f32 {
    0.5 + 0.5 * snoise_4d(p.x, p.y, p.z, t)
}

pub fn pnoise_1d(xi: f32, period: f32) -> f32 {
    let x = (xi % period) + if xi < 0.0 { period } else { 0.0 };
    ((period - x) * noise_1d(x) + x * noise_1d(x - period)) / period
}

pub fn pnoise_2d(xi: f32, yi: f32, w: f32, h: f32) -> f32 {
    let x = (xi % w) + if xi < 0.0 { w } else { 0.0 };
    let y = (yi % h) + if yi < 0.0 { h } else { 0.0 };
    let w_x = w - x;
    let h_y = h - y;
    let x_w = x - w;
    let y_h = y - h;
    (noise_2d(x, y) * w_x * h_y + noise_2d(x_w, y) * x * h_y + noise_2d(x_w, y_h) * x * y + noise_2d(x, y_h) * w_x * y)
        / (w * h)
}

pub fn pnoise_3d(xi: f32, yi: f32, zi: f32, w: f32, h: f32, d: f32) -> f32 {
    let x = (xi % w) + if xi < 0.0 { w } else { 0.0 };
    let y = (yi % h) + if yi < 0.0 { h } else { 0.0 };
    let z = (zi % d) + if zi < 0.0 { d } else { 0.0 };
    let w_x = w - x;
    let h_y = h - y;
    let d_z = d - z;
    let x_w = x - w;
    let y_h = y - h;
    let z_d = z - d;
    let xy = x * y;
    let h_yx_d_z = h_y * d_z;
    let h_yx_z = h_y * z;
    let w_xx_y = w_x * y;
    (
        noise_3d(x, y, z) * w_x * h_yx_d_z
            + noise_3d(x, y_h, z) * w_xx_y * d_z
            + noise_3d(x_w, y, z) * x * h_yx_d_z
            + noise_3d(x_w, y_h, z) * xy * d_z
            + noise_3d(x_w, y_h, z_d) * xy * z
            + noise_3d(x, y, z_d) * w_x * h_yx_z
            + noise_3d(x, y_h, z_d) * w_xx_y * z
            + noise_3d(x_w, y, z_d) * x * h_yx_z
    ) / (w * h * d)
}

pub fn pnoise_4d(xi: f32, yi: f32, zi: f32, ti: f32, w: f32, h: f32, d: f32, p: f32) -> f32 {
    let x = (xi % w) + if xi < 0.0 { w } else { 0.0 };
    let y = (yi % h) + if yi < 0.0 { h } else { 0.0 };
    let z = (zi % d) + if zi < 0.0 { d } else { 0.0 };
    let t = (ti % p) + if ti < 0.0 { p } else { 0.0 };
    let w_x = w - x;
    let h_y = h - y;
    let d_z = d - z;
    let p_t = p - t;
    let x_w = x - w;
    let y_h = y - h;
    let z_d = z - d;
    let t_p = t - p;
    let xy = x * y;
    let d_zxp_t = d_z * p_t;
    let zxp_t = z * p_t;
    let zxt = z * t;
    let d_zxt = d_z * t;
    let w_xx_y = w_x * y;
    let w_xxh_y = w_x * h_y;
    let xxh_y = x * h_y;
    (
        noise_4d(x, y, z, t) * w_xxh_y * d_zxp_t
            + noise_4d(x_w, y, z, t) * xxh_y * d_zxp_t
            + noise_4d(x_w, y_h, z, t) * xy * d_zxp_t
            + noise_4d(x, y_h, z, t) * w_xx_y * d_zxp_t
            + noise_4d(x_w, y_h, z_d, t) * xy * zxp_t
            + noise_4d(x, y, z_d, t) * w_xxh_y * zxp_t
            + noise_4d(x, y_h, z_d, t) * w_xx_y * zxp_t
            + noise_4d(x_w, y, z_d, t) * xxh_y * zxp_t
            + noise_4d(x, y, z, t_p) * w_xxh_y * d_zxt
            + noise_4d(x_w, y, z, t_p) * xxh_y * d_zxt
            + noise_4d(x_w, y_h, z, t_p) * xy * d_zxt
            + noise_4d(x, y_h, z, t_p) * w_xx_y * d_zxt
            + noise_4d(x_w, y_h, z_d, t_p) * xy * zxt
            + noise_4d(x, y, z_d, t_p) * w_xxh_y * zxt
            + noise_4d(x, y_h, z_d, t_p) * w_xx_y * zxt
            + noise_4d(x_w, y, z_d, t_p) * xxh_y * zxt
    ) / (w * h * d * t)
}

pub fn pnoise_p2(p: &Point2, periodx: f32, periody: f32) -> f32 {
    pnoise_2d(p.x, p.y, periodx, periody)
}

pub fn pnoise_p3(p: &Point3, period: &Vector3) -> f32 {
    pnoise_3d(p.x, p.y, p.z, period.x, period.y, period.z)
}

pub fn pnoise_p3t(p: &Point3, t: f32, pperiod: &Vector3, tperiod: f32) -> f32 {
    pnoise_4d(p.x, p.y, p.z, t, pperiod.x, pperiod.y, pperiod.z, tperiod)
}

pub fn spnoise_1d(xi: f32, period: f32) -> f32 {
    let x = (xi % period) + if xi < 0.0 { period } else { 0.0 };
    ((period - x) * snoise_1d(x) + x * snoise_1d(x - period)) / period
}

pub fn spnoise_2d(xi: f32, yi: f32, w: f32, h: f32) -> f32 {
    let x = (xi % w) + if xi < 0.0 { w } else { 0.0 };
    let y = (yi % h) + if yi < 0.0 { h } else { 0.0 };
    let w_x = w - x;
    let h_y = h - y;
    let x_w = x - w;
    let y_h = y - h;
    (snoise_2d(x, y) * w_x * h_y + snoise_2d(x_w, y) * x * h_y + snoise_2d(x_w, y_h) * x * y + snoise_2d(x, y_h) * w_x * y)
        / (w * h)
}

pub fn spnoise_3d(xi: f32, yi: f32, zi: f32, w: f32, h: f32, d: f32) -> f32 {
    let x = (xi % w) + if xi < 0.0 { w } else { 0.0 };
    let y = (yi % h) + if yi < 0.0 { h } else { 0.0 };
    let z = (zi % d) + if zi < 0.0 { d } else { 0.0 };
    let w_x = w - x;
    let h_y = h - y;
    let d_z = d - z;
    let x_w = x - w;
    let y_h = y - h;
    let z_d = z - d;
    let xy = x * y;
    let h_yx_d_z = h_y * d_z;
    let h_yx_z = h_y * z;
    let w_xx_y = w_x * y;
    (
        snoise_3d(x, y, z) * w_x * h_yx_d_z
            + snoise_3d(x, y_h, z) * w_xx_y * d_z
            + snoise_3d(x_w, y, z) * x * h_yx_d_z
            + snoise_3d(x_w, y_h, z) * xy * d_z
            + snoise_3d(x_w, y_h, z_d) * xy * z
            + snoise_3d(x, y, z_d) * w_x * h_yx_z
            + snoise_3d(x, y_h, z_d) * w_xx_y * z
            + snoise_3d(x_w, y, z_d) * x * h_yx_z
    ) / (w * h * d)
}

pub fn spnoise_4d(xi: f32, yi: f32, zi: f32, ti: f32, w: f32, h: f32, d: f32, p: f32) -> f32 {
    let x = (xi % w) + if xi < 0.0 { w } else { 0.0 };
    let y = (yi % h) + if yi < 0.0 { h } else { 0.0 };
    let z = (zi % d) + if zi < 0.0 { d } else { 0.0 };
    let t = (ti % p) + if ti < 0.0 { p } else { 0.0 };
    let w_x = w - x;
    let h_y = h - y;
    let d_z = d - z;
    let p_t = p - t;
    let x_w = x - w;
    let y_h = y - h;
    let z_d = z - d;
    let t_p = t - p;
    let xy = x * y;
    let d_zxp_t = d_z * p_t;
    let zxp_t = z * p_t;
    let zxt = z * t;
    let d_zxt = d_z * t;
    let w_xx_y = w_x * y;
    let w_xxh_y = w_x * h_y;
    let xxh_y = x * h_y;
    (
        snoise_4d(x, y, z, t) * w_xxh_y * d_zxp_t
            + snoise_4d(x_w, y, z, t) * xxh_y * d_zxp_t
            + snoise_4d(x_w, y_h, z, t) * xy * d_zxp_t
            + snoise_4d(x, y_h, z, t) * w_xx_y * d_zxp_t
            + snoise_4d(x_w, y_h, z_d, t) * xy * zxp_t
            + snoise_4d(x, y, z_d, t) * w_xxh_y * zxp_t
            + snoise_4d(x, y_h, z_d, t) * w_xx_y * zxp_t
            + snoise_4d(x_w, y, z_d, t) * xxh_y * zxp_t
            + snoise_4d(x, y, z, t_p) * w_xxh_y * d_zxt
            + snoise_4d(x_w, y, z, t_p) * xxh_y * d_zxt
            + snoise_4d(x_w, y_h, z, t_p) * xy * d_zxt
            + snoise_4d(x, y_h, z, t_p) * w_xx_y * d_zxt
            + snoise_4d(x_w, y_h, z_d, t_p) * xy * zxt
            + snoise_4d(x, y, z_d, t_p) * w_xxh_y * zxt
            + snoise_4d(x, y_h, z_d, t_p) * w_xx_y * zxt
            + snoise_4d(x_w, y, z_d, t_p) * xxh_y * zxt
    ) / (w * h * d * t)
}

pub fn spnoise_p2(p: &Point2, periodx: f32, periody: f32) -> f32 {
    spnoise_2d(p.x, p.y, periodx, periody)
}

pub fn spnoise_p3(p: &Point3, period: &Vector3) -> f32 {
    spnoise_3d(p.x, p.y, p.z, period.x, period.y, period.z)
}

pub fn spnoise_p3t(p: &Point3, t: f32, pperiod: &Vector3, tperiod: f32) -> f32 {
    spnoise_4d(p.x, p.y, p.z, t, pperiod.x, pperiod.y, pperiod.z, tperiod)
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(t: f32, a: f32, b: f32) -> f32 {
    a + t * (b - a)
}

fn grad1(hash: i32, x: f32) -> f32 {
    let h = hash & 0x1;
    x * G1[h as usize]
}

fn grad2(hash: i32, x: f32, y: f32) -> f32 {
    let h = hash & 0x3;
    x * G2[h as usize][0] + y * G2[h as usize][1]
}

fn grad3(hash: i32, x: f32, y: f32, z: f32) -> f32 {
    let h = hash & 15;
    x * G3[h as usize][0] + y * G3[h as usize][1] + z * G3[h as usize][2]
}

fn grad4(hash: i32, x: f32, y: f32, z: f32, w: f32) -> f32 {
    let h = hash & 31;
    x * G4[h as usize][0] + y * G4[h as usize][1] + z * G4[h as usize][2] + w * G4[h as usize][3]
}

pub fn snoise_point2(p: &Point2) -> f32 {
    snoise_2d(p.x, p.y)
}

pub fn snoise_point3(p: &Point3) -> f32 {
    snoise_3d(p.x, p.y, p.z)
}

pub fn snoise_point3t(p: &Point3, t: f32) -> f32 {
    snoise_4d(p.x, p.y, p.z, t)
}

pub fn noise_point2(p: &Point2) -> f32 {
    0.5 + 0.5 * snoise_2d(p.x, p.y)
}

pub fn noise_point3(p: &Point3) -> f32 {
    0.5 + 0.5 * snoise_3d(p.x, p.y, p.z)
}

pub fn noise_point3t(p: &Point3, t: f32) -> f32 {
    0.5 + 0.5 * snoise_4d(p.x, p.y, p.z, t)
}

pub fn pnoise_point2(p: &Point2, periodx: f32, periody: f32) -> f32 {
    pnoise_2d(p.x, p.y, periodx, periody)
}

pub fn pnoise_point3(p: &Point3, period: &Vector3) -> f32 {
    pnoise_3d(p.x, p.y, p.z, period.x, period.y, period.z)
}

pub fn pnoise_point3t(p: &Point3, t: f32, pperiod: &Vector3, tperiod: f32) -> f32 {
    pnoise_4d(p.x, p.y, p.z, t, pperiod.x, pperiod.y, pperiod.z, tperiod)
}

pub fn spnoise_point2(p: &Point2, periodx: f32, periody: f32) -> f32 {
    spnoise_2d(p.x, p.y, periodx, periody)
}

pub fn spnoise_point3(p: &Point3, period: &Vector3) -> f32 {
    spnoise_3d(p.x, p.y, p.z, period.x, period.y, period.z)
}

pub fn spnoise_point3t(p: &Point3, t: f32, pperiod: &Vector3, tperiod: f32) -> f32 {
    spnoise_4d(p.x, p.y, p.z, t, pperiod.x, pperiod.y, pperiod.z, tperiod)
}
