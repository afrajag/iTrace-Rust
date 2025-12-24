use std::sync::OnceLock;

use crate::image::regular_spectral_curve::RegularSpectralCurve;
use crate::image::spectral_curve::SpectralCurve;
use crate::image::XyzColor;

pub struct ChromaticitySpectrum {
    m1: f32,
    m2: f32,
}

impl ChromaticitySpectrum {
    pub fn new(x: f32, y: f32) -> Self {
        let denom = 0.0241 + 0.2562 * x - 0.7341 * y;
        let m1 = (-1.3515 - 1.7703 * x + 5.9114 * y) / denom;
        let m2 = (0.03 - 31.4424 * x + 30.0717 * y) / denom;
        Self { m1, m2 }
    }

    fn s0_curve() -> &'static RegularSpectralCurve {
        static S0: OnceLock<RegularSpectralCurve> = OnceLock::new();
        S0.get_or_init(|| RegularSpectralCurve::new(S0_AMPLITUDES.to_vec(), 300.0, 830.0))
    }

    fn s1_curve() -> &'static RegularSpectralCurve {
        static S1: OnceLock<RegularSpectralCurve> = OnceLock::new();
        S1.get_or_init(|| RegularSpectralCurve::new(S1_AMPLITUDES.to_vec(), 300.0, 830.0))
    }

    fn s2_curve() -> &'static RegularSpectralCurve {
        static S2: OnceLock<RegularSpectralCurve> = OnceLock::new();
        S2.get_or_init(|| RegularSpectralCurve::new(S2_AMPLITUDES.to_vec(), 300.0, 830.0))
    }

    fn s0_xyz() -> &'static XyzColor {
        static XYZ: OnceLock<XyzColor> = OnceLock::new();
        XYZ.get_or_init(|| Self::s0_curve().to_xyz())
    }

    fn s1_xyz() -> &'static XyzColor {
        static XYZ: OnceLock<XyzColor> = OnceLock::new();
        XYZ.get_or_init(|| Self::s1_curve().to_xyz())
    }

    fn s2_xyz() -> &'static XyzColor {
        static XYZ: OnceLock<XyzColor> = OnceLock::new();
        XYZ.get_or_init(|| Self::s2_curve().to_xyz())
    }

    pub fn chromaticity_xyz(x: f32, y: f32) -> XyzColor {
        let denom = 0.0241 + 0.2562 * x - 0.7341 * y;
        let m1 = (-1.3515 - 1.7703 * x + 5.9114 * y) / denom;
        let m2 = (0.03 - 31.4424 * x + 30.0717 * y) / denom;
        let sx = Self::s0_xyz().x + m1 * Self::s1_xyz().x + m2 * Self::s2_xyz().x;
        let sy = Self::s0_xyz().y + m1 * Self::s1_xyz().y + m2 * Self::s2_xyz().y;
        let sz = Self::s0_xyz().z + m1 * Self::s1_xyz().z + m2 * Self::s2_xyz().z;
        XyzColor::new(sx, sy, sz)
    }
}

impl SpectralCurve for ChromaticitySpectrum {
    fn sample(&self, lambda: f32) -> f32 {
        Self::s0_curve().sample(lambda) + self.m1 * Self::s1_curve().sample(lambda) + self.m2 * Self::s2_curve().sample(lambda)
    }
}

const S0_AMPLITUDES: &[f32] = &[
    0.04, 6.0, 29.6, 55.3, 57.3, 61.8, 61.5, 68.8, 63.4, 65.8, 94.8, 104.8, 105.9, 96.8, 113.9, 125.6, 125.5, 121.3, 121.3, 113.5,
    113.1, 110.8, 106.5, 108.8, 105.3, 104.4, 100.0, 96.0, 95.1, 89.1, 90.5, 90.3, 88.4, 84.0, 85.1, 81.9, 82.6, 84.9, 81.3, 71.9,
    74.3, 76.4, 63.3, 71.7, 77.0, 65.2, 47.7, 68.6, 65.0, 66.0, 61.0, 53.3, 58.9, 61.9,
];

const S1_AMPLITUDES: &[f32] = &[
    0.02, 4.5, 22.4, 42.0, 40.6, 41.6, 38.0, 42.4, 38.5, 35.0, 43.4, 46.3, 43.9, 37.1, 36.7, 35.9, 32.6, 27.9, 24.3, 20.1, 16.2,
    13.2, 8.6, 6.1, 4.2, 1.9, 0.0, -1.6, -3.5, -3.5, -5.8, -7.2, -8.6, -9.5, -10.9, -10.7, -12.0, -14.0, -13.6, -12.0, -13.3,
    -12.9, -10.6, -11.6, -12.2, -10.2, -7.8, -11.2, -10.4, -10.6, -9.7, -8.3, -9.3, -9.8,
];

const S2_AMPLITUDES: &[f32] = &[
    0.0, 2.0, 4.0, 8.5, 7.8, 6.7, 5.3, 6.1, 3.0, 1.2, -1.1, -0.5, -0.7, -1.2, -2.6, -2.9, -2.8, -2.6, -2.6, -1.8, -1.5, -1.3, -1.2,
    -1.0, -0.5, -0.3, 0.0, 0.2, 0.5, 2.1, 3.2, 4.1, 4.7, 5.1, 6.7, 7.3, 8.6, 9.8, 10.2, 8.3, 9.6, 8.5, 7.0, 7.6, 8.0, 6.7, 5.2,
    7.4, 6.8, 7.0, 6.4, 5.5, 6.1, 6.5,
];
