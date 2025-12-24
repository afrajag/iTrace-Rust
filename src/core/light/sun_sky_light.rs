use std::sync::Arc;

use crate::core::parameter::light::{LightParameter, SunSkyLightParameter};
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{IntersectionState, LightSample, LightSource, PrimitiveList, RenderObject, Shader, ShadingState};
use crate::image::{ChromaticitySpectrum, Color, ConstantSpectralCurve, IrregularSpectralCurve, RegularSpectralCurve, SpectralCurve};
use crate::math::{BoundingBox, MathUtils, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::ITraceAPI;
use once_cell::sync::OnceCell;

/// Procedural sun and sky light based on the Preetham model.
#[derive(Clone)]
pub struct SunSkyLight {
    num_sky_samples: i32,
    basis: OrthoNormalBasis,
    ground_extend_sky: bool,
    ground_color: Color,
    sun_dir_world: Vector3,
    turbidity: f32,
    sun_dir: Vector3,
    sun_spectral_radiance: Option<Arc<dyn SpectralCurve>>, // computed spectrum
    sun_color: Color,
    sun_theta: f32,
    zenith_y: f64,
    zenith_x: f64,
    zenith_yc: f64,
    perez_y: [f64; 5],
    perez_x: [f64; 5],
    perez_yz: [f64; 5],
    jacobian: f32,
    col_histogram: Vec<f32>,
    image_histogram: Vec<Vec<f32>>,
}

impl Default for SunSkyLight {
    fn default() -> Self {
        let mut light = Self {
            num_sky_samples: 64,
            basis: OrthoNormalBasis::make_from_wv(&Vector3::new(0.0, 0.0, 1.0), &Vector3::new(0.0, 1.0, 0.0)),
            ground_extend_sky: false,
            ground_color: Color::BLACK,
            sun_dir_world: Vector3::new(1.0, 1.0, 1.0),
            turbidity: 6.0,
            sun_dir: Vector3::new(0.0, 0.0, 1.0),
            sun_spectral_radiance: None,
            sun_color: Color::BLACK,
            sun_theta: 0.0,
            zenith_y: 0.0,
            zenith_x: 0.0,
            zenith_yc: 0.0,
            perez_y: [0.0; 5],
            perez_x: [0.0; 5],
            perez_yz: [0.0; 5],
            jacobian: 0.0,
            col_histogram: Vec::new(),
            image_histogram: Vec::new(),
        };
        light.init_sun_sky();
        light
    }

}

impl SunSkyLight {
    const SOL_AMPLITUDES: [f32; 38] = [
        165.5, 162.3, 211.2, 258.8, 258.2, 242.3, 267.6, 296.6, 305.4, 300.6, 306.6, 288.3, 287.1, 278.2, 271.0, 272.3, 263.6, 255.0,
        250.6, 253.1, 253.5, 251.3, 246.3, 241.7, 236.8, 232.1, 228.2, 223.4, 219.7, 215.3, 211.0, 207.3, 202.4, 198.7, 194.3, 190.7,
        186.3, 182.6,
    ];

    const K_O_WAVELENGTHS: [f32; 64] = [
        300.0, 305.0, 310.0, 315.0, 320.0, 325.0, 330.0, 335.0, 340.0, 345.0, 350.0, 355.0, 445.0, 450.0, 455.0, 460.0, 465.0, 470.0,
        475.0, 480.0, 485.0, 490.0, 495.0, 500.0, 505.0, 510.0, 515.0, 520.0, 525.0, 530.0, 535.0, 540.0, 545.0, 550.0, 555.0, 560.0,
        565.0, 570.0, 575.0, 580.0, 585.0, 590.0, 595.0, 600.0, 605.0, 610.0, 620.0, 630.0, 640.0, 650.0, 660.0, 670.0, 680.0, 690.0,
        700.0, 710.0, 720.0, 730.0, 740.0, 750.0, 760.0, 770.0, 780.0, 790.0,
    ];

    const K_O_AMPLITUDES: [f32; 64] = [
        10.0, 4.8, 2.7, 1.35, 0.8, 0.380, 0.160, 0.075, 0.04, 0.019, 0.007, 0.0, 0.003, 0.003, 0.004, 0.006, 0.008, 0.009, 0.012, 0.014,
        0.017, 0.021, 0.025, 0.03, 0.035, 0.04, 0.045, 0.048, 0.057, 0.063, 0.07, 0.075, 0.08, 0.085, 0.095, 0.103, 0.110, 0.12, 0.122,
        0.12, 0.118, 0.115, 0.12, 0.125, 0.130, 0.12, 0.105, 0.09, 0.079, 0.067, 0.057, 0.048, 0.036, 0.028, 0.023, 0.018, 0.014, 0.011,
        0.010, 0.009, 0.007, 0.004, 0.0, 0.0,
    ];

    const K_G_WAVELENGTHS: [f32; 4] = [759.0, 760.0, 770.0, 771.0];
    const K_G_AMPLITUDES: [f32; 4] = [0.0, 3.0, 0.210, 0.0];

    const K_WA_WAVELENGTHS: [f32; 13] = [
        689.0, 690.0, 700.0, 710.0, 720.0, 730.0, 740.0, 750.0, 760.0, 770.0, 780.0, 790.0, 800.0,
    ];
    // Note: values match Java's scientific-notation constants exactly.
    const K_WA_AMPLITUDES: [f32; 13] = [0.0, 0.0160, 0.0240, 0.0125, 1.0000, 0.8700, 0.0610, 0.0010, 0.00001, 0.00001, 0.0006, 0.0175, 0.0360];

    fn sol_curve() -> &'static RegularSpectralCurve {
        static SOL: OnceCell<RegularSpectralCurve> = OnceCell::new();
        SOL.get_or_init(|| RegularSpectralCurve::new(Self::SOL_AMPLITUDES.to_vec(), 380.0, 750.0))
    }

    fn k_o_curve() -> &'static IrregularSpectralCurve {
        static K_O: OnceCell<IrregularSpectralCurve> = OnceCell::new();
        K_O.get_or_init(|| IrregularSpectralCurve::new(Self::K_O_WAVELENGTHS.to_vec(), Self::K_O_AMPLITUDES.to_vec()))
    }

    fn k_g_curve() -> &'static IrregularSpectralCurve {
        static K_G: OnceCell<IrregularSpectralCurve> = OnceCell::new();
        K_G.get_or_init(|| IrregularSpectralCurve::new(Self::K_G_WAVELENGTHS.to_vec(), Self::K_G_AMPLITUDES.to_vec()))
    }

    fn k_wa_curve() -> &'static IrregularSpectralCurve {
        static K_WA: OnceCell<IrregularSpectralCurve> = OnceCell::new();
        K_WA.get_or_init(|| IrregularSpectralCurve::new(Self::K_WA_WAVELENGTHS.to_vec(), Self::K_WA_AMPLITUDES.to_vec()))
    }

    fn compute_attenuated_sunlight(theta: f32, turbidity: f32) -> RegularSpectralCurve {
        let mut data = vec![0.0f32; 91];
        let alpha = 1.3f64;
        let lozone = 0.35f64;
        let w = 2.0f64;
        let beta = 0.04608365822050f64 * turbidity as f64 - 0.04586025928522f64;
        let m = 1.0f64 / ((theta as f64).cos() + 0.000940 * (1.6386 - theta as f64).powf(-1.253));
        for (i, lambda) in (350..=800).step_by(5).enumerate() {
            let lambda_nm = lambda as f64 / 1000.0;
            let tau_r = (-m * 0.008735 * lambda_nm.powf(-4.08)).exp();
            let tau_a = (-m * beta * lambda_nm.powf(-alpha)).exp();
            let tau_o = (-m * Self::k_o_curve().sample(lambda as f32) as f64 * lozone).exp();
            let tau_g = (-1.41 * Self::k_g_curve().sample(lambda as f32) as f64 * m / (1.0 + 118.93 * Self::k_g_curve().sample(lambda as f32) as f64 * m).powf(0.45)).exp();
            let tau_wa = (-0.2385 * Self::k_wa_curve().sample(lambda as f32) as f64 * w * m / (1.0 + 20.07 * Self::k_wa_curve().sample(lambda as f32) as f64 * w * m).powf(0.45)).exp();
            let amp = Self::sol_curve().sample(lambda as f32) as f64 * tau_r * tau_a * tau_o * tau_g * tau_wa;
            data[i] = amp as f32;
        }
        RegularSpectralCurve::new(data, 350.0, 800.0)
    }

    fn perez_function(lam: &[f64; 5], theta: f64, gamma: f64, lvz: f64, sun_theta: f64) -> f64 {
        let den = (1.0 + lam[0] * (lam[1].exp()))
            * (1.0 + lam[2] * (lam[3] * sun_theta).exp() + lam[4] * sun_theta.cos() * sun_theta.cos());
        let num = (1.0 + lam[0] * (lam[1] / theta.cos()).exp())
            * (1.0 + lam[2] * (lam[3] * gamma).exp() + lam[4] * gamma.cos() * gamma.cos());
        lvz * num / den
    }

    fn get_direction(u: f32, v: f32) -> Vector3 {
        // Match Java's float->double promotion behavior: compute trig in f64, then cast to f32.
        let theta = (u as f64) * 2.0 * std::f64::consts::PI;
        let phi = (v as f64) * std::f64::consts::PI;
        let sin_phi = phi.sin();
        Vector3::new(
            (-sin_phi * theta.cos()) as f32,
            (phi.cos()) as f32,
            (sin_phi * theta.sin()) as f32,
        )
    }

    fn get_sky_rgb(&self, mut dir: Vector3) -> Color {
        if dir.z < 0.0 && !self.ground_extend_sky {
            return self.ground_color;
        }
        if dir.z < 0.001 {
            dir.z = 0.001;
        }
        dir.normalize();
        // Match Java: acos computed in double and then used in double perez model.
        let theta = (MathUtils::clamp_f(dir.z, -1.0, 1.0) as f64).acos();
        let gamma = (MathUtils::clamp_f(Vector3::dot(&dir, &self.sun_dir), -1.0, 1.0) as f64).acos();
        let sun_theta = self.sun_theta as f64;
        let x = Self::perez_function(&self.perez_x, theta, gamma, self.zenith_x, sun_theta);
        let y = Self::perez_function(&self.perez_yz, theta, gamma, self.zenith_yc, sun_theta);
        let y_lum = Self::perez_function(&self.perez_y, theta, gamma, self.zenith_y, sun_theta) * 1e-4;
        let c = ChromaticitySpectrum::chromaticity_xyz(x as f32, y as f32);
        let x_val = c.x * y_lum as f32 / c.y;
        let z_val = c.z * y_lum as f32 / c.y;
        crate::image::RgbSpace::srgb().convert_xyz_to_rgb(&crate::image::XyzColor::new(x_val, y_lum as f32, z_val))
    }

    fn init_sun_sky(&mut self) {
        self.sun_dir_world.normalize();
        self.sun_dir = self.basis.untransform(&self.sun_dir_world);
        self.sun_dir.normalize();
        // Match Java: acos computed in double, then stored into float.
        self.sun_theta = (MathUtils::clamp_f(self.sun_dir.z, -1.0, 1.0) as f64).acos() as f32;
        if self.sun_dir.z > 0.0 {
            let spec = Self::compute_attenuated_sunlight(self.sun_theta, self.turbidity);
            self.sun_spectral_radiance = Some(Arc::new(spec));
            let mut xyz = self.sun_spectral_radiance.as_ref().unwrap().to_xyz();
            xyz.mul(1e-4);
            self.sun_color = crate::image::RgbSpace::srgb().convert_xyz_to_rgb(&xyz);
            self.sun_color.constrain_rgb();
        } else {
            self.sun_spectral_radiance = Some(Arc::new(ConstantSpectralCurve::new(0.0)));
            self.sun_color = Color::BLACK;
        }

        let theta2 = self.sun_theta * self.sun_theta;
        let theta3 = self.sun_theta * theta2;
        let t = self.turbidity as f64;
        let t2 = t * t;
        let chi = (4.0 / 9.0 - t / 120.0) * (std::f64::consts::PI - 2.0 * self.sun_theta as f64);
        self.zenith_y = (4.0453 * t - 4.9710) * chi.tan() - 0.2155 * t + 2.4192;
        self.zenith_y *= 1000.0;
        self.zenith_x = (0.00165 * theta3 as f64 - 0.00374 * theta2 as f64 + 0.00208 * self.sun_theta as f64) * t2
            + (-0.02902 * theta3 as f64 + 0.06377 * theta2 as f64 - 0.03202 * self.sun_theta as f64 + 0.00394) * t
            + (0.11693 * theta3 as f64 - 0.21196 * theta2 as f64 + 0.06052 * self.sun_theta as f64 + 0.25885);
        self.zenith_yc = (0.00275 * theta3 as f64 - 0.00610 * theta2 as f64 + 0.00316 * self.sun_theta as f64) * t2
            + (-0.04212 * theta3 as f64 + 0.08970 * theta2 as f64 - 0.04153 * self.sun_theta as f64 + 0.00515) * t
            + (0.15346 * theta3 as f64 - 0.26756 * theta2 as f64 + 0.06669 * self.sun_theta as f64 + 0.26688);

        self.perez_y[0] = 0.17872 * t - 1.46303;
        self.perez_y[1] = -0.35540 * t + 0.42749;
        self.perez_y[2] = -0.02266 * t + 5.32505;
        self.perez_y[3] = 0.12064 * t - 2.57705;
        self.perez_y[4] = -0.06696 * t + 0.37027;

        self.perez_x[0] = -0.01925 * t - 0.25922;
        self.perez_x[1] = -0.06651 * t + 0.00081;
        self.perez_x[2] = -0.00041 * t + 0.21247;
        self.perez_x[3] = -0.06409 * t - 0.89887;
        self.perez_x[4] = -0.00325 * t + 0.04517;

        self.perez_yz[0] = -0.01669 * t - 0.26078;
        self.perez_yz[1] = -0.09495 * t + 0.00921;
        self.perez_yz[2] = -0.00792 * t + 0.21023;
        self.perez_yz[3] = -0.04405 * t - 1.65369;
        self.perez_yz[4] = -0.01092 * t + 0.05291;

        let w = 32usize;
        let h = 32usize;
        self.image_histogram = vec![vec![0.0; h]; w];
        self.col_histogram = vec![0.0; w];
        let du = 1.0f32 / w as f32;
        let dv = 1.0f32 / h as f32;
        let pi = std::f32::consts::PI;
        for x in 0..w {
            for y in 0..h {
                let u = (x as f32 + 0.5) * du;
                let v = (y as f32 + 0.5) * dv;
                let c = self.get_sky_rgb(Self::get_direction(u, v));
                let mut value = c.luminance() * (pi * v).sin();
                if y > 0 {
                    value += self.image_histogram[x][y - 1];
                }
                self.image_histogram[x][y] = value;
            }
            self.col_histogram[x] = self.image_histogram[x][h - 1];
            if x > 0 {
                self.col_histogram[x] += self.col_histogram[x - 1];
            }
            let denom = self.image_histogram[x][h - 1];
            if denom > 0.0 {
                for y in 0..h {
                    self.image_histogram[x][y] /= denom;
                }
            }
        }
        let denom = self.col_histogram[w - 1];
        if denom > 0.0 {
            for x in 0..w {
                self.col_histogram[x] /= denom;
            }
        }
        // Match Java: jacobian = (float)(2 * Math.PI * Math.PI) / (w * h)
        self.jacobian = ((2.0f64 * std::f64::consts::PI * std::f64::consts::PI) / ((w * h) as f64)) as f32;
    }

    fn sample_distribution(&self, rand_x: f64, rand_y: f64) -> Option<(f32, f32, f32, f32)> {
        if self.col_histogram.is_empty() || self.image_histogram.is_empty() {
            return None;
        }
        let mut x = 0usize;
        while x < self.col_histogram.len() - 1 && rand_x >= self.col_histogram[x] as f64 {
            x += 1;
        }
        let row = &self.image_histogram[x];
        let mut y = 0usize;
        while y < row.len() - 1 && rand_y >= row[y] as f64 {
            y += 1;
        }
        let px = if x == 0 { self.col_histogram[0] } else { self.col_histogram[x] - self.col_histogram[x - 1] };
        let py = if y == 0 { row[0] } else { row[y] - row[y - 1] };
        if px <= 0.0 || py <= 0.0 {
            return None;
        }
        // Match Java: randX/randY are double; histogram values are float but promoted to double
        // for the division; only then cast to float.
        let u = if x == 0 {
            (rand_x / self.col_histogram[0] as f64) as f32
        } else {
            let denom = (self.col_histogram[x] - self.col_histogram[x - 1]) as f64;
            ((rand_x - self.col_histogram[x - 1] as f64) / denom) as f32
        };
        let v = if y == 0 {
            (rand_y / row[0] as f64) as f32
        } else {
            let denom = (row[y] - row[y - 1]) as f64;
            ((rand_y - row[y - 1] as f64) / denom) as f32
        };
        let su = (x as f32 + u) / self.col_histogram.len() as f32;
        let sv = (y as f32 + v) / row.len() as f32;
        Some((su, sv, px, py))
    }
}

impl RenderObject for SunSkyLight {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        // Match Java behavior: only update basis if parameters are present.
        match (pl.get_vector_opt(SunSkyLightParameter::PARAM_UP), pl.get_vector_opt(SunSkyLightParameter::PARAM_EAST)) {
            (Some(up), Some(east)) => {
                self.basis = OrthoNormalBasis::make_from_wv(&up, &east);
            }
            (Some(up), None) => {
                self.basis = OrthoNormalBasis::make_from_w(&up);
            }
            (None, _) => {}
        }
        self.num_sky_samples = pl.get_int(LightParameter::PARAM_SAMPLES, self.num_sky_samples);
        self.sun_dir_world = pl.get_vector(SunSkyLightParameter::PARAM_SUN_DIRECTION, self.sun_dir_world);
        self.turbidity = pl.get_float(SunSkyLightParameter::PARAM_TURBIDITY, self.turbidity);
        self.ground_extend_sky = pl.get_boolean(SunSkyLightParameter::PARAM_GROUND_EXTENDSKY, self.ground_extend_sky);
        self.ground_color = pl.get_color(SunSkyLightParameter::PARAM_GROUND_COLOR, self.ground_color);
        self.init_sun_sky();
        true
    }
}

impl PrimitiveList for SunSkyLight {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> { None }
    fn get_num_primitives(&self) -> i32 { 1 }
    fn get_primitive_bound(&self, _prim_id: i32, _i: i32) -> f32 { 0.0 }
    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        if ray.get_max() == f32::INFINITY {
            state.set_intersection(0);
        }
    }
    fn prepare_shading_state(&self, state: &mut ShadingState) {
        if !state.include_lights() {
            return;
        }
        let inst_ptr = state.instance_ptr();
        if inst_ptr.is_null() {
            return;
        }
        // Safety: pointer originates from the scene's owned instance list.
        let inst = unsafe { &*inst_ptr };
        if let Some(shader) = inst.get_shader(0) {
            state.set_shader(Some(shader));
        }
    }
    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}

impl LightSource for SunSkyLight {
    fn get_num_samples(&self) -> i32 { 1 + self.num_sky_samples }

    fn get_samples(&self, state: &mut ShadingState) {
        let (Some(p), Some(n), Some(ng)) = (state.point().cloned(), state.normal().cloned(), state.geo_normal().cloned()) else { return; };
        if Vector3::dot(&self.sun_dir_world, &ng) > 0.0 && Vector3::dot(&self.sun_dir_world, &n) > 0.0 {
            let mut sample = LightSample::new();
            let mut shadow = Ray::from_point_dir(&p, &self.sun_dir_world);
            shadow.set_max(f32::MAX);
            sample.set_shadow_ray(shadow);
            sample.set_radiance(self.sun_color, self.sun_color);
            sample.trace_shadow(state);
            state.add_sample(sample);
        }
        let samples = if state.diffuse_depth() > 0 { 1 } else { self.num_sky_samples };
        for i in 0..samples {
            let rand_x = state.get_random(i, 0, samples);
            let rand_y = state.get_random(i, 1, samples);
            let Some((su, sv, px, py)) = self.sample_distribution(rand_x, rand_y) else { continue; };
            // Match Java: sin computed in double.
            let sin_term = ((sv as f64) * std::f64::consts::PI).sin() as f32;
            let inv_p = sin_term * self.jacobian / (samples as f32 * px * py);
            let local_dir = Self::get_direction(su, sv);
            let dir = self.basis.transform(&local_dir);
            if Vector3::dot(&dir, &ng) > 0.0 && Vector3::dot(&dir, &n) > 0.0 {
                let mut sample = LightSample::new();
                let mut shadow = Ray::from_point_dir(&p, &dir);
                // Match Java: avoid max=INFINITY so the sky dome primitive doesn't self-intersect.
                shadow.set_max(f32::MAX);
                sample.set_shadow_ray(shadow);
                let mut radiance = self.get_sky_rgb(local_dir);
                radiance.scale(inv_p);
                sample.set_radiance(radiance, radiance);
                sample.trace_shadow(state);
                state.add_sample(sample);
            }
        }
    }

    fn get_photon(&self, _x1: f64, _y1: f64, _x2: f64, _y2: f64, _p: &mut Point3, _dir: &mut Vector3, _power: &mut Color) {}

    fn get_power(&self) -> f32 { 0.0 }

    fn create_instance(&self) -> Option<crate::core::Instance> {
        // Mirror Java: create a temporary instance that uses this light as both primitive and shader
        // so rays that miss geometry can intersect and shade against the sky dome.
        let light_arc = Arc::new(self.clone());
        let primitives: Arc<dyn PrimitiveList> = light_arc.clone();
        let shader: Arc<dyn Shader> = light_arc.clone();
        let inst_arc = crate::core::Instance::create_temporary(primitives, Matrix4::IDENTITY, shader)?;
        match Arc::try_unwrap(inst_arc) {
            Ok(inst) => Some(inst),
            Err(shared) => Some((*shared).clone()),
        }
    }
}

impl Shader for SunSkyLight {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        let Some(ray) = state.ray() else { return Color::BLACK; };
        let local = self.basis.untransform(&ray.direction());
        self.get_sky_rgb(local).constrain_rgb().copy()
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}

