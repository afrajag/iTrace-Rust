use std::sync::Arc;

use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{IntersectionState, LightSample, LightSource, PrimitiveList, RenderObject, Shader, ShadingState};
use crate::image::Color;
use crate::math::{BoundingBox, Matrix4, Point3, Vector3};
use crate::ITraceAPI;

/// Simplified Cornell box light: creates a ceiling area light spanning corner0->corner1.
/// Wall colors are currently ignored but parsed so the scene loads cleanly.
#[derive(Clone)]
pub struct CornellBoxLight {
    corner0: Point3,
    corner1: Point3,
    emit: Color,
    samples: i32,
}

impl Default for CornellBoxLight {
    fn default() -> Self {
        Self {
            corner0: Point3::new(-60.0, -60.0, 0.0),
            corner1: Point3::new(60.0, 60.0, 100.0),
            emit: Color::WHITE,
            samples: 16,
        }
    }
}

impl RenderObject for CornellBoxLight {
    fn update(&mut self, pl: &mut ParameterList, _api: &mut ITraceAPI) -> bool {
        self.corner0 = pl.get_point("corner0", self.corner0);
        self.corner1 = pl.get_point("corner1", self.corner1);
        self.emit = pl.get_color("emit", self.emit);
        self.samples = pl.get_int("samples", self.samples).max(1);

        // Parse wall colors for compatibility, even though they are not yet used for geometry.
        let _ = pl.get_color("left", Color::BLACK);
        let _ = pl.get_color("right", Color::BLACK);
        let _ = pl.get_color("top", Color::BLACK);
        let _ = pl.get_color("bottom", Color::BLACK);
        let _ = pl.get_color("back", Color::BLACK);
        true
    }
}

impl PrimitiveList for CornellBoxLight {
    fn as_any(&self) -> &dyn std::any::Any { self }

    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> { None }
    fn get_num_primitives(&self) -> i32 { 1 }
    fn get_primitive_bound(&self, _prim_id: i32, _i: i32) -> f32 { 0.0 }
    fn intersect_primitive(&self, ray: &mut Ray, _prim_id: i32, state: &mut IntersectionState) {
        // Let rays that miss geometry hit the environment light.
        if ray.get_max() == f32::INFINITY {
            state.set_intersection(0);
        }
    }
    fn prepare_shading_state(&self, state: &mut ShadingState) {
        state.set_shader(Some(Arc::new(self.clone())));
    }
    fn get_baking_primitives(&self) -> Option<Box<dyn PrimitiveList>> { None }
}

impl LightSource for CornellBoxLight {
    fn get_num_samples(&self) -> i32 { self.samples }

    fn get_samples(&self, state: &mut ShadingState) {
        let (Some(p), Some(n)) = (state.point().cloned(), state.normal().cloned()) else { return; };
        let min = Point3::new(self.corner0.x.min(self.corner1.x), self.corner0.y.min(self.corner1.y), self.corner0.z.min(self.corner1.z));
        let max = Point3::new(self.corner0.x.max(self.corner1.x), self.corner0.y.max(self.corner1.y), self.corner0.z.max(self.corner1.z));

        // Match Java CornellBox.getSamples(): only generate samples for points inside the box
        // and below the ceiling.
        if p.x < min.x || p.x > max.x || p.y < min.y || p.y > max.y || p.z < min.z || p.z >= max.z {
            return;
        }

        let area = (max.x - min.x).abs() * (max.y - min.y).abs();
        if area <= 0.0 { return; }
        let n_samples = if state.diffuse_depth() > 0 { 1 } else { self.samples.max(1) };
        let a = area / n_samples as f32;

        for i in 0..n_samples {
            // Random offset on unit square (stratified by sample index).
            let rx = state.get_random(i, 0, n_samples) as f32;
            let ry = state.get_random(i, 1, n_samples) as f32;

            let lp = Point3::new(
                min.x * (1.0 - rx) + max.x * rx,
                min.y * (1.0 - ry) + max.y * ry,
                max.z - 0.001,
            );

            let mut sample = LightSample::new();
            let shadow = Ray::from_points(&p, &lp);
            sample.set_shadow_ray(shadow);

            // Check that the direction of the sample is the same as the normal.
            let cos_nx = sample.dot(&n);
            if cos_nx <= 0.0 {
                // Java returns early here.
                return;
            }

            // Light source facing point? (check with light source normal)
            let cos_ny = sample.shadow_ray().map(|r| r.dz).unwrap_or(0.0);
            if cos_ny > 0.0 {
                let r = sample.shadow_ray().map(|r| r.get_max()).unwrap_or(0.0);
                let g = cos_ny / (r * r).max(1e-12);
                let scale = g * a;

                let mut rad = self.emit;
                rad.scale(scale);
                sample.set_radiance(rad, rad);
                sample.trace_shadow(state);
                state.add_sample(sample);
            }
        }
    }

    fn get_photon(&self, _x1: f64, _y1: f64, _x2: f64, _y2: f64, _p: &mut Point3, _dir: &mut Vector3, _power: &mut Color) {}
    fn get_power(&self) -> f32 { self.emit.luminance() * (self.corner1.x - self.corner0.x).abs() * (self.corner1.y - self.corner0.y).abs() }

    fn create_instance(&self) -> Option<crate::core::Instance> {
        let light_arc = Arc::new(self.clone());
        let primitives: Arc<dyn PrimitiveList> = light_arc.clone();
        let shader: Arc<dyn Shader> = light_arc.clone();
        crate::core::Instance::create_temporary(primitives, Matrix4::IDENTITY, shader)
    }
}

impl Shader for CornellBoxLight {
    fn get_radiance(&self, state: &ShadingState) -> Color {
        // Environment fallback; returns a constant if a ray hits the light dome.
        let Some(ray) = state.ray() else { return Color::BLACK; };
        let dir = ray.direction();
        if dir.z > 0.0 { self.emit } else { Color::BLACK }
    }
    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {}
}
