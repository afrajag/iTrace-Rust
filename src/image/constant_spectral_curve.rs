use crate::image::spectral_curve::SpectralCurve;

/// Constant spectral curve used for simple analytic spectra.
pub struct ConstantSpectralCurve {
    amp: f32,
}

impl ConstantSpectralCurve {
    pub fn new(amp: f32) -> Self {
        Self { amp }
    }
}

impl SpectralCurve for ConstantSpectralCurve {
    fn sample(&self, _lambda: f32) -> f32 {
        self.amp
    }
}
