use crate::core::gi::GIEngine;
use crate::core::parameter::gi::PathTracingGIParameter;
use crate::core::{Options, Ray, Scene, ShadingState};
use crate::image::Color;
use crate::math::Vector3;
use crate::system::{Module, UI};

use std::sync::Arc;

/// Path tracing GI engine for diffuse illumination.
pub struct PathTracingGIEngine {
    samples: i32,
}

impl Default for PathTracingGIEngine {
    fn default() -> Self {
        Self { samples: 16 }
    }
}

impl GIEngine for PathTracingGIEngine {
    fn init(&mut self, options: &mut Options, _scene: &Scene) -> bool {
        self.samples = options.get_int(PathTracingGIParameter::PARAM_SAMPLES, self.samples).max(0);
        UI::print_info(Module::LIGHT, format!("Path tracer settings:"));
        UI::print_info(Module::LIGHT, format!("  * Samples: {}", self.samples));
        true
    }

    fn get_irradiance(&self, state: &ShadingState, _diffuse_reflectance: &Color) -> Color {
        // Match Java: disabled when samples <= 0.
        if self.samples <= 0 {
            return Color::BLACK;
        }
        let Some(onb) = state.basis() else { return Color::BLACK; };
        let mut irr = Color::BLACK;
        let mut w = Vector3::default();
        let n = if state.diffuse_depth() == 0 { self.samples } else { 1 };
        for i in 0..n {
            let p = match state.point() { Some(p) => p, None => continue };

            #[cfg(feature = "phase_timing")]
            let _p_overhead = crate::core::profile::scope(crate::core::profile::Phase::GISampleOverhead);

            let xi = state.get_random(i, 0, n) as f32;
            let xj = state.get_random(i, 1, n) as f32;
            let phi = xi * 2.0 * std::f32::consts::PI;
            let cos_phi = phi.cos();
            let sin_phi = phi.sin();
            let sin_theta = xj.sqrt();
            let cos_theta = (1.0 - xj).sqrt();
            w.x = cos_phi * sin_theta;
            w.y = sin_phi * sin_theta;
            w.z = cos_theta;
            let dir = onb.transform(&w);
            let ray = Ray::from_point_dir(p, &dir);

            #[cfg(feature = "phase_timing")]
            drop(_p_overhead);

            #[cfg(feature = "phase_timing")]
            let _p_call = crate::core::profile::scope(crate::core::profile::Phase::GIGatherCall);
            let fg = state.trace_final_gather(ray, i);
            #[cfg(feature = "phase_timing")]
            drop(_p_call);

            if let Some(mut temp) = fg {
                let inst_ptr = temp.instance_ptr();
                if !inst_ptr.is_null() {
                    #[cfg(feature = "phase_timing")]
                    let _p = crate::core::profile::scope(crate::core::profile::Phase::GIGatherPrepare);
                    // Safety: `instance_ptr` originates from the scene's owned instance list.
                    unsafe { (&*inst_ptr).prepare_shading_state(&mut temp) };
                    #[cfg(feature = "phase_timing")]
                    drop(_p);
                }
                if let Some(shader_ptr) = temp.shader().map(Arc::as_ptr) {
                    #[cfg(feature = "phase_timing")]
                    let _p = crate::core::profile::scope(crate::core::profile::Phase::GIGatherShade);
                    // Avoid an `Arc` clone on this extremely hot path.
                    // Safety: `shader_ptr` comes from an `Arc` stored inside `temp` and is
                    // used only within this scope, while `temp` is still alive.
                    let c = unsafe { (&*shader_ptr).get_radiance(&mut temp) };
                    #[cfg(feature = "phase_timing")]
                    drop(_p);
                    irr.add(&c);
                }
            }
        }
        irr.scale(std::f32::consts::PI / n as f32);
        irr
    }

    fn get_global_radiance(&self, _state: &ShadingState) -> Color {
        Color::BLACK
    }
}
