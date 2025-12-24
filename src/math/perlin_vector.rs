use super::{perlin_scalar, point2::Point2, point3::Point3, vector3::Vector3};

const P1X: f32 = 0.34;
const P1Y: f32 = 0.66;
const P1Z: f32 = 0.237;
const P2X: f32 = 0.011;
const P2Y: f32 = 0.845;
const P2Z: f32 = 0.037;
const P3X: f32 = 0.34;
const P3Y: f32 = 0.12;
const P3Z: f32 = 0.9;

pub fn snoise_1d(x: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::snoise_1d(x + P1X),
        perlin_scalar::snoise_1d(x + P2X),
        perlin_scalar::snoise_1d(x + P3X),
    )
}

pub fn snoise_2d(x: f32, y: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::snoise_2d(x + P1X, y + P1Y),
        perlin_scalar::snoise_2d(x + P2X, y + P2Y),
        perlin_scalar::snoise_2d(x + P3X, y + P3Y),
    )
}

pub fn snoise_3d(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::snoise_3d(x + P1X, y + P1Y, z + P1Z),
        perlin_scalar::snoise_3d(x + P2X, y + P2Y, z + P2Z),
        perlin_scalar::snoise_3d(x + P3X, y + P3Y, z + P3Z),
    )
}

pub fn snoise_4d(x: f32, y: f32, z: f32, t: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::snoise_4d(x + P1X, y + P1Y, z + P1Z, t),
        perlin_scalar::snoise_4d(x + P2X, y + P2Y, z + P2Z, t),
        perlin_scalar::snoise_4d(x + P3X, y + P3Y, z + P3Z, t),
    )
}

pub fn snoise_point2(p: &Point2) -> Vector3 {
    snoise_2d(p.x, p.y)
}

pub fn snoise_point3(p: &Point3) -> Vector3 {
    snoise_3d(p.x, p.y, p.z)
}

pub fn snoise_point3t(p: &Point3, t: f32) -> Vector3 {
    snoise_4d(p.x, p.y, p.z, t)
}

pub fn noise_1d(x: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::noise_1d(x + P1X),
        perlin_scalar::noise_1d(x + P2X),
        perlin_scalar::noise_1d(x + P3X),
    )
}

pub fn noise_2d(x: f32, y: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::noise_2d(x + P1X, y + P1Y),
        perlin_scalar::noise_2d(x + P2X, y + P2Y),
        perlin_scalar::noise_2d(x + P3X, y + P3Y),
    )
}

pub fn noise_3d(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::noise_3d(x + P1X, y + P1Y, z + P1Z),
        perlin_scalar::noise_3d(x + P2X, y + P2Y, z + P2Z),
        perlin_scalar::noise_3d(x + P3X, y + P3Y, z + P3Z),
    )
}

pub fn noise_4d(x: f32, y: f32, z: f32, t: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::noise_4d(x + P1X, y + P1Y, z + P1Z, t),
        perlin_scalar::noise_4d(x + P2X, y + P2Y, z + P2Z, t),
        perlin_scalar::noise_4d(x + P3X, y + P3Y, z + P3Z, t),
    )
}

pub fn noise_point2(p: &Point2) -> Vector3 {
    noise_2d(p.x, p.y)
}

pub fn noise_point3(p: &Point3) -> Vector3 {
    noise_3d(p.x, p.y, p.z)
}

pub fn noise_point3t(p: &Point3, t: f32) -> Vector3 {
    noise_4d(p.x, p.y, p.z, t)
}

pub fn pnoise_1d(x: f32, period: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::pnoise_1d(x + P1X, period),
        perlin_scalar::pnoise_1d(x + P2X, period),
        perlin_scalar::pnoise_1d(x + P3X, period),
    )
}

pub fn pnoise_2d(x: f32, y: f32, w: f32, h: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::pnoise_2d(x + P1X, y + P1Y, w, h),
        perlin_scalar::pnoise_2d(x + P2X, y + P2Y, w, h),
        perlin_scalar::pnoise_2d(x + P3X, y + P3Y, w, h),
    )
}

pub fn pnoise_3d(x: f32, y: f32, z: f32, w: f32, h: f32, d: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::pnoise_3d(x + P1X, y + P1Y, z + P1Z, w, h, d),
        perlin_scalar::pnoise_3d(x + P2X, y + P2Y, z + P2Z, w, h, d),
        perlin_scalar::pnoise_3d(x + P3X, y + P3Y, z + P3Z, w, h, d),
    )
}

pub fn pnoise_4d(x: f32, y: f32, z: f32, t: f32, w: f32, h: f32, d: f32, p: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::pnoise_4d(x + P1X, y + P1Y, z + P1Z, t, w, h, d, p),
        perlin_scalar::pnoise_4d(x + P2X, y + P2Y, z + P2Z, t, w, h, d, p),
        perlin_scalar::pnoise_4d(x + P3X, y + P3Y, z + P3Z, t, w, h, d, p),
    )
}

pub fn pnoise_point2(p: &Point2, periodx: f32, periody: f32) -> Vector3 {
    pnoise_2d(p.x, p.y, periodx, periody)
}

pub fn pnoise_point3(p: &Point3, period: &Vector3) -> Vector3 {
    pnoise_3d(p.x, p.y, p.z, period.x, period.y, period.z)
}

pub fn pnoise_point3t(p: &Point3, t: f32, pperiod: &Vector3, tperiod: f32) -> Vector3 {
    pnoise_4d(p.x, p.y, p.z, t, pperiod.x, pperiod.y, pperiod.z, tperiod)
}

pub fn spnoise_1d(x: f32, period: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::spnoise_1d(x + P1X, period),
        perlin_scalar::spnoise_1d(x + P2X, period),
        perlin_scalar::spnoise_1d(x + P3X, period),
    )
}

pub fn spnoise_2d(x: f32, y: f32, w: f32, h: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::spnoise_2d(x + P1X, y + P1Y, w, h),
        perlin_scalar::spnoise_2d(x + P2X, y + P2Y, w, h),
        perlin_scalar::spnoise_2d(x + P3X, y + P3Y, w, h),
    )
}

pub fn spnoise_3d(x: f32, y: f32, z: f32, w: f32, h: f32, d: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::spnoise_3d(x + P1X, y + P1Y, z + P1Z, w, h, d),
        perlin_scalar::spnoise_3d(x + P2X, y + P2Y, z + P2Z, w, h, d),
        perlin_scalar::spnoise_3d(x + P3X, y + P3Y, z + P3Z, w, h, d),
    )
}

pub fn spnoise_4d(x: f32, y: f32, z: f32, t: f32, w: f32, h: f32, d: f32, p: f32) -> Vector3 {
    Vector3::new(
        perlin_scalar::spnoise_4d(x + P1X, y + P1Y, z + P1Z, t, w, h, d, p),
        perlin_scalar::spnoise_4d(x + P2X, y + P2Y, z + P2Z, t, w, h, d, p),
        perlin_scalar::spnoise_4d(x + P3X, y + P3Y, z + P3Z, t, w, h, d, p),
    )
}

pub fn spnoise_point2(p: &Point2, periodx: f32, periody: f32) -> Vector3 {
    spnoise_2d(p.x, p.y, periodx, periody)
}

pub fn spnoise_point3(p: &Point3, period: &Vector3) -> Vector3 {
    spnoise_3d(p.x, p.y, p.z, period.x, period.y, period.z)
}

pub fn spnoise_point3t(p: &Point3, t: f32, pperiod: &Vector3, tperiod: f32) -> Vector3 {
    spnoise_4d(p.x, p.y, p.z, t, pperiod.x, pperiod.y, pperiod.z, tperiod)
}
