use crate::image::spectral_curve::SpectralCurve;

pub struct BlackbodySpectrum {
    temp: f32,
}

impl BlackbodySpectrum {
    pub fn new(temp: f32) -> Self {
        Self { temp }
    }
}

impl SpectralCurve for BlackbodySpectrum {
    fn sample(&self, lambda: f32) -> f32 {
        let wavelength = lambda as f64 * 1e-9;
        let numerator = 3.74183e-16 * wavelength.powf(-5.0);
        let denom = (1.4388e-2 / (wavelength * self.temp as f64)).exp() - 1.0;
        (numerator / denom) as f32
    }
}
