use crate::image::spectral_curve::SpectralCurve;

pub struct IrregularSpectralCurve {
    wavelengths: Vec<f32>,
    amplitudes: Vec<f32>,
}

impl IrregularSpectralCurve {
    pub fn new(wavelengths: Vec<f32>, amplitudes: Vec<f32>) -> Self {
        if wavelengths.len() != amplitudes.len() {
            panic!(
                "Error creating irregular spectral curve: {} wavelengths and {} amplitudes",
                wavelengths.len(),
                amplitudes.len()
            );
        }
        for i in 1..wavelengths.len() {
            if wavelengths[i - 1] >= wavelengths[i] {
                panic!(
                    "Error creating irregular spectral curve: values are not sorted - error at index {}",
                    i
                );
            }
        }
        Self { wavelengths, amplitudes }
    }
}

impl SpectralCurve for IrregularSpectralCurve {
    fn sample(&self, lambda: f32) -> f32 {
        if self.wavelengths.is_empty() {
            return 0.0;
        }
        if self.wavelengths.len() == 1 || lambda <= self.wavelengths[0] {
            return self.amplitudes[0];
        }
        if lambda >= *self.wavelengths.last().unwrap() {
            return *self.amplitudes.last().unwrap();
        }
        for i in 1..self.wavelengths.len() {
            if lambda < self.wavelengths[i] {
                let dx = (lambda - self.wavelengths[i - 1]) / (self.wavelengths[i] - self.wavelengths[i - 1]);
                return (1.0 - dx) * self.amplitudes[i - 1] + dx * self.amplitudes[i];
            }
        }
        *self.amplitudes.last().unwrap()
    }
}
