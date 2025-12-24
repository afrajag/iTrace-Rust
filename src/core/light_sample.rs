use crate::core::ray::Ray;
use crate::core::ShadingState;
use crate::image::Color;
use crate::math::Vector3;
use crate::system::{Module, UI};

/// Represents a sample from a light source toward a shaded point.
#[derive(Clone, Debug, Default)]
pub struct LightSample {
    shadow_ray: Option<Ray>,
    ldiff: Option<Color>,
    lspec: Option<Color>,
    pub next: Option<Box<LightSample>>, // linked list style like Java
}

impl LightSample {
    /// Creates a new (invalid) light sample.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_valid(&self) -> bool {
        self.shadow_ray.is_some() && self.ldiff.is_some() && self.lspec.is_some()
    }

    pub fn set_shadow_ray(&mut self, ray: Ray) {
        self.shadow_ray = Some(ray);
    }

    pub fn trace_shadow(&mut self, state: &ShadingState) {
        if let Some(shadow_ray) = self.shadow_ray.as_ref() {
            let mut do_log = false;
            let mut do_deep_trace = false;
            let mut shadow_i = 0;

            if crate::core::probe::probe_shadow_enabled() {
                if let Some((px, py)) = crate::core::probe::probe_pixel_from_env() {
                    let rx = state.raster_x();
                    let ry = state.raster_y();
                    let cam_x = rx.floor() as i32;
                    let cam_y = ry.floor() as i32;
                    let img_y = state
                        .scene_ptr()
                        .and_then(|p| unsafe { p.as_ref() }.map(|s| s.image_height() - 1 - cam_y))
                        .unwrap_or(0);
                    if cam_x == px && img_y == py {
                        shadow_i = crate::core::probe::shadow_probe_next_index();
                        do_log = crate::core::probe::shadow_probe_consume();
                        if crate::core::probe::probe_shadow_trace_enabled() {
                            if let Some(pick) = crate::core::probe::probe_shadow_pick() {
                                do_deep_trace = shadow_i == pick;
                            }
                        }
                    }
                }
            }

            if do_deep_trace {
                UI::print_info(
                    Module::SCENE,
                    format!(
                        "PROBE shadow-deep from inst={:p} prim={} p=({:.9},{:.9},{:.9})",
                        state.instance_ptr(),
                        state.primitive_id(),
                        state.point().map(|p| p.x).unwrap_or(f32::NAN),
                        state.point().map(|p| p.y).unwrap_or(f32::NAN),
                        state.point().map(|p| p.z).unwrap_or(f32::NAN),
                    ),
                );
            }

            let opacity = if do_deep_trace {
                let _guard = crate::core::probe::TraceProbeGuard::activate();
                state.trace_shadow(shadow_ray)
            } else {
                state.trace_shadow(shadow_ray)
            };

            if do_deep_trace {
                UI::print_info(
                    Module::SCENE,
                    format!(
                        "PROBE shadow-deep opacity=({:.9},{:.9},{:.9})",
                        opacity.r, opacity.g, opacity.b
                    ),
                );
            }

            if do_log {
                UI::print_info(
                    Module::SCENE,
                    format!(
                        "PROBE shadow i={} o=({:.9},{:.9},{:.9}) d=({:.9},{:.9},{:.9}) t=[{:.9},{:.9}] opacity=({:.9},{:.9},{:.9}){}",
                        shadow_i,
                        shadow_ray.ox,
                        shadow_ray.oy,
                        shadow_ray.oz,
                        shadow_ray.dx,
                        shadow_ray.dy,
                        shadow_ray.dz,
                        shadow_ray.get_min(),
                        shadow_ray.get_max(),
                        opacity.r,
                        opacity.g,
                        opacity.b,
                        if do_deep_trace { " DEEP" } else { "" }
                    ),
                );
            }

            if let (Some(ld), Some(ls)) = (self.ldiff.as_mut(), self.lspec.as_mut()) {
                let ld_src = *ld;
                let ls_src = *ls;
                // Use per-channel opacity to attenuate radiance like the Java implementation.
                Color::blend_mask(&ld_src, &Color::BLACK, &opacity, ld);
                Color::blend_mask(&ls_src, &Color::BLACK, &opacity, ls);
            }
        }
    }

    pub fn shadow_ray(&self) -> Option<&Ray> {
        self.shadow_ray.as_ref()
    }

    pub fn diffuse_radiance(&self) -> Option<&Color> {
        self.ldiff.as_ref()
    }

    pub fn specular_radiance(&self) -> Option<&Color> {
        self.lspec.as_ref()
    }

    pub fn set_radiance(&mut self, d: Color, s: Color) {
        self.ldiff = Some(d);
        self.lspec = Some(s);
    }

    pub fn dot(&self, v: &Vector3) -> f32 {
        self.shadow_ray
            .as_ref()
            .map(|r| r.dot_vec(v))
            .unwrap_or(0.0)
    }
}
