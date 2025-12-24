use crate::image::spectral_curve::SpectralCurve;

pub struct RegularSpectralCurve {
    spectrum: Vec<f32>,
    lambda_min: f32,
    lambda_max: f32,
    inv_delta: f32,
}

impl RegularSpectralCurve {
    pub fn new(spectrum: Vec<f32>, lambda_min: f32, lambda_max: f32) -> Self {
        let delta = (lambda_max - lambda_min) / (spectrum.len() as f32 - 1.0);
        let inv_delta = 1.0 / delta;
        Self { spectrum, lambda_min, lambda_max, inv_delta }
    }
}

impl SpectralCurve for RegularSpectralCurve {
    fn sample(&self, lambda: f32) -> f32 {
        if lambda < self.lambda_min || lambda > self.lambda_max {
            return 0.0;
        }
        let x = (lambda - self.lambda_min) * self.inv_delta;
        let b0 = x.floor() as usize;
        let b1 = (b0 + 1).min(self.spectrum.len() - 1);
        let dx = x - b0 as f32;
        (1.0 - dx) * self.spectrum[b0] + dx * self.spectrum[b1]
    }
}
