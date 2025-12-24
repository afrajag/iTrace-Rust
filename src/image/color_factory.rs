use std::str::FromStr;

use thiserror::Error;

use crate::image::rgb_space::RgbSpace;
use crate::image::{BlackbodySpectrum, Color, RegularSpectralCurve, SpectralCurve, XyzColor};

#[derive(Debug, Error)]
pub enum ColorSpecificationError {
    #[error("unknown colorspace {0}")]
    UnknownColorspace(String),
    #[error("invalid data length, expecting {expected} values, found {found}")]
    InvalidDataLength { expected: usize, found: usize },
    #[error("invalid spectrum specification")]
    InvalidSpectrum,
    #[error("missing spectrum data")]
    MissingSpectrumData,
    #[error("unable to parse spectrum wavelength range")]
    SpectrumParseError,
}

pub struct ColorFactory;

impl ColorFactory {
    pub fn get_internal_colorspace() -> &'static str {
        "sRGB linear"
    }

    pub fn get_required_data_values(colorspace: Option<&str>) -> i32 {
        match colorspace {
            None => 3,
            Some("sRGB nonlinear") => 3,
            Some("sRGB linear") => 3,
            Some("XYZ") => 3,
            Some("blackbody") => 1,
            Some(cs) if cs.starts_with("spectrum") => -1,
            _ => -2,
        }
    }

    pub fn create_color(colorspace: Option<&str>, data: &[f32]) -> Result<Color, ColorSpecificationError> {
        let required = Self::get_required_data_values(colorspace);
        if required == -2 {
            return Err(ColorSpecificationError::UnknownColorspace(colorspace.unwrap_or("<null>").to_string()));
        }
        if required != -1 && required as usize != data.len() {
            return Err(ColorSpecificationError::InvalidDataLength { expected: required as usize, found: data.len() });
        }

        match colorspace {
            None => Ok(Color::new(data[0], data[1], data[2])),
            Some("sRGB nonlinear") => {
                let mut c = Color::new(data[0], data[1], data[2]);
                c.to_linear();
                Ok(c)
            }
            Some("sRGB linear") => Ok(Color::new(data[0], data[1], data[2])),
            Some("XYZ") => Ok(RgbSpace::srgb().convert_xyz_to_rgb(&XyzColor::new(data[0], data[1], data[2]))),
            Some("blackbody") => Ok(RgbSpace::srgb().convert_xyz_to_rgb(&BlackbodySpectrum::new(data[0]).to_xyz())),
            Some(cs) if cs.starts_with("spectrum") => {
                let tokens: Vec<&str> = cs.split_whitespace().collect();
                if tokens.len() != 3 {
                    return Err(ColorSpecificationError::InvalidSpectrum);
                }
                if data.is_empty() {
                    return Err(ColorSpecificationError::MissingSpectrumData);
                }
                let lambda_min = f32::from_str(tokens[1]).map_err(|_| ColorSpecificationError::SpectrumParseError)?;
                let lambda_max = f32::from_str(tokens[2]).map_err(|_| ColorSpecificationError::SpectrumParseError)?;
                let curve = RegularSpectralCurve::new(data.to_vec(), lambda_min, lambda_max);
                Ok(RgbSpace::srgb().convert_xyz_to_rgb(&curve.to_xyz()))
            }
            Some(other) => Err(ColorSpecificationError::UnknownColorspace(other.to_string())),
        }
    }
}
