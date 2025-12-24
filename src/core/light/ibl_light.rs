use std::sync::Arc;

use crate::core::parameter::light::{ImageBasedLightParameter, LightParameter};
use crate::core::parameter_list::ParameterList;
use crate::core::ray::Ray;
use crate::core::{IntersectionState, LightSample, LightSource, PrimitiveList, RenderObject, Shader, ShadingState, Texture, TextureCache};
use crate::image::Color;
use crate::math::{BoundingBox, Matrix4, OrthoNormalBasis, Point3, Vector3};
use crate::math::qmc;
use crate::system::{Module, UI};
use crate::ITraceAPI;

/// Image-based environment light with importance sampling and optional fixed samples.
#[derive(Clone)]
pub struct IBLLight {
    texture: Option<Arc<Texture>>,
    basis: OrthoNormalBasis,
    num_samples: i32,
    num_low_samples: i32,
    jacobian: f32,
    col_histogram: Vec<f32>,
    image_histogram: Vec<Vec<f32>>,
    samples: Vec<Vector3>,
    low_samples: Vec<Vector3>,
    colors: Vec<Color>,
    low_colors: Vec<Color>,
    center: Vector3,
    up: Vector3,
}

impl Default for IBLLight {
    fn default() -> Self {
        let center = Vector3::new(0.0, 0.0, -1.0);
        let up = Vector3::new(0.0, 1.0, 0.0);
        let mut basis = OrthoNormalBasis::make_from_wv(&center, &up);
        basis.swap_wu();
        basis.flip_v();
        Self {
            texture: None,
            basis,
            num_samples: 64,
            num_low_samples: 8,
            jacobian: 0.0,
            col_histogram: Vec::new(),
            image_histogram: Vec::new(),
            samples: Vec::new(),
            low_samples: Vec::new(),
            colors: Vec::new(),
            low_colors: Vec::new(),
            center,
            up,
        }
    }
}

impl IBLLight {
    fn update_basis(&mut self) {
        let mut basis = OrthoNormalBasis::make_from_wv(&self.center, &self.up);
        basis.swap_wu();
        basis.flip_v();
        self.basis = basis;
    }

    fn rebuild_histograms(&mut self, bitmap: &crate::image::Bitmap) {
        let w = bitmap.width();
        let h = bitmap.height();
        if w == 0 || h == 0 {
            self.col_histogram.clear();
            self.image_histogram.clear();
            return;
        }

        self.image_histogram = vec![vec![0.0; h]; w];
        self.col_histogram = vec![0.0; w];

        let du = 1.0f32 / w as f32;
        let dv = 1.0f32 / h as f32;
        let pi = std::f32::consts::PI;
        for x in 0..w {
            for y in 0..h {
                let u = (x as f32 + 0.5) * du;
                let v = (y as f32 + 0.5) * dv;
                let c = self.texture.as_ref().map(|t| t.get_pixel(u, v)).unwrap_or(Color::BLACK);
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
        self.jacobian = (2.0 * pi * pi) / ((w * h) as f32);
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

        let u = if x == 0 {
            (rand_x as f32) / self.col_histogram[0]
        } else {
            (rand_x as f32 - self.col_histogram[x - 1]) / px
        };
        let v = if y == 0 {
            (rand_y as f32) / row[0]
        } else {
            (rand_y as f32 - row[y - 1]) / py
        };

        let su = (x as f32 + u) / self.col_histogram.len() as f32;
        let sv = (y as f32 + v) / row.len() as f32;
        Some((su, sv, px, py))
    }

    fn generate_fixed_samples(&self, count: i32) -> (Vec<Vector3>, Vec<Color>) {
        let mut samples = Vec::new();
        let mut colors = Vec::new();
        if self.texture.is_none() || self.col_histogram.is_empty() {
            return (samples, colors);
        }
        samples.reserve(count as usize);
        colors.reserve(count as usize);
        for i in 0..count {
            let rand_x = i as f64 / count as f64;
            let rand_y = qmc::halton(0, i as i32);
            if let Some((su, sv, px, py)) = self.sample_distribution(rand_x, rand_y) {
                let inv_p = (sv * std::f32::consts::PI).sin() * self.jacobian / (count as f32 * px * py);
                let mut dir = self.get_direction(su, sv);
                dir = self.basis.transform(&dir);
                samples.push(dir);
                if let Some(tex) = self.texture.as_ref() {
                    let mut c = tex.get_pixel(su, sv);
                    c.scale(inv_p);
                    colors.push(c);
                }
            }
        }
        (samples, colors)
    }

    fn get_color(&self, dir: &Vector3) -> Color {
        //   phi   = acos(dir.y)
        //   theta = atan2(dir.z, dir.x)
        //   u     = 0.5 - 0.5 * theta / PI
        //   v     = phi / PI
        // Note: due to x being negated in get_direction(), atan2(z, x) naturally yields
        // a "pi - theta"-style value and the u formula inverts it back to [0,1).
        let phi = dir.y.acos();
        let theta = dir.z.atan2(dir.x);
        let mut u = 0.5 - 0.5 * theta / std::f32::consts::PI;
        // Wrap to [0,1) for robustness.
        u -= u.floor();
        let v = phi / std::f32::consts::PI;
        self.texture
            .as_ref()
            .map(|t| t.get_pixel(u, v))
            .unwrap_or(Color::BLACK)
    }

    fn get_direction(&self, u: f32, v: f32) -> Vector3 {
        let theta = u * 2.0 * std::f32::consts::PI;
        let phi = v * std::f32::consts::PI;
        let sin_phi = phi.sin();
        Vector3::new(-sin_phi * theta.cos(), phi.cos(), sin_phi * theta.sin())
    }
}

impl RenderObject for IBLLight {
    fn update(&mut self, pl: &mut ParameterList, api: &mut ITraceAPI) -> bool {
        self.center = pl.get_vector(ImageBasedLightParameter::PARAM_CENTER, self.center);
        self.up = pl.get_vector(ImageBasedLightParameter::PARAM_UP, self.up);
        self.update_basis();
        self.num_samples = pl.get_int(LightParameter::PARAM_SAMPLES, self.num_samples);
        self.num_low_samples = pl.get_int(ImageBasedLightParameter::PARAM_LOW_SAMPLES, self.num_low_samples);

        let filename_opt = pl.get_optional_string(ImageBasedLightParameter::PARAM_TEXTURE);
        if let Some(filename) = filename_opt.as_ref() {
            let resolved = api.resolve_texture_path(filename);
            self.texture = Some(TextureCache::get_texture(&resolved, false));
        }

        let Some(tex) = self.texture.as_ref() else {
            UI::print_warning(Module::LIGHT, "Image-based light requires a texture".to_string());
            return false;
        };
        let bitmap = tex.bitmap();
        if bitmap.width() == 0 || bitmap.height() == 0 {
            UI::print_warning(Module::LIGHT, "IBL texture has zero resolution".to_string());
            return false;
        }
        if filename_opt.is_some() {
            self.rebuild_histograms(&bitmap);
        }

        if pl.get_boolean(ImageBasedLightParameter::PARAM_FIXED, !self.samples.is_empty()) {
            (self.samples, self.colors) = self.generate_fixed_samples(self.num_samples);
            (self.low_samples, self.low_colors) = self.generate_fixed_samples(self.num_low_samples);
        } else {
            self.samples.clear();
            self.low_samples.clear();
            self.colors.clear();
            self.low_colors.clear();
        }
        true
    }
}

impl PrimitiveList for IBLLight {
    fn get_world_bounds(&self, _o2w: Option<&Matrix4>) -> Option<BoundingBox> { None }
    fn as_any(&self) -> &dyn std::any::Any { self }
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

impl LightSource for IBLLight {
    fn get_num_samples(&self) -> i32 { self.num_samples }

    fn get_samples(&self, state: &mut ShadingState) {
        let Some(tex) = self.texture.as_ref() else { return; };
        let Some(p) = state.point().cloned() else { return; };
        let Some(ng) = state.geo_normal().cloned() else { return; };
        let Some(n) = state.normal().cloned() else { return; };

        if self.samples.is_empty() {
            let n_samples = if state.diffuse_depth() > 0 { 1 } else { self.num_samples };
            for i in 0..n_samples {
                let rand_x = state.get_random(i, 0, n_samples);
                let rand_y = state.get_random(i, 1, n_samples);
                let Some((su, sv, px, py)) = self.sample_distribution(rand_x, rand_y) else { continue; };
                let inv_p = (sv * std::f32::consts::PI).sin() * self.jacobian / (n_samples as f32 * px * py);
                let mut dir = self.get_direction(su, sv);
                dir = self.basis.transform(&dir);
                if Vector3::dot(&dir, &ng) > 0.0 && Vector3::dot(&dir, &n) > 0.0 {
                    let mut sample = LightSample::new();
                    let mut shadow = Ray::from_point_dir(&p, &dir);
                    // Match Java: avoid max=INFINITY so the environment primitive doesn't self-intersect.
                    shadow.set_max(f32::MAX);
                    sample.set_shadow_ray(shadow);
                    let mut radiance = tex.get_pixel(su, sv);
                    radiance.scale(inv_p);
                    sample.set_radiance(radiance, radiance);
                    sample.trace_shadow(state);
                    state.add_sample(sample);
                }
            }
        } else {
            let (dirs, cols, count) = if state.diffuse_depth() > 0 {
                (&self.low_samples, &self.low_colors, self.num_low_samples)
            } else {
                (&self.samples, &self.colors, self.num_samples)
            };
            for i in 0..count {
                if let (Some(dir), Some(color)) = (dirs.get(i as usize), cols.get(i as usize)) {
                    if Vector3::dot(dir, &ng) > 0.0 && Vector3::dot(dir, &n) > 0.0 {
                        let mut sample = LightSample::new();
                        let mut shadow = Ray::from_point_dir(&p, dir);
                        // Match Java: avoid max=INFINITY so the environment primitive doesn't self-intersect.
                        shadow.set_max(f32::MAX);
                        sample.set_shadow_ray(shadow);
                        sample.set_radiance(*color, *color);
                        sample.trace_shadow(state);
                        state.add_sample(sample);
                    }
                }
            }
        }
    }

    fn get_photon(&self, _x1: f64, _y1: f64, _x2: f64, _y2: f64, _p: &mut Point3, _dir: &mut Vector3, _power: &mut Color) {
        // not implemented in Java
    }

    fn get_power(&self) -> f32 { 0.0 }

    fn create_instance(&self) -> Option<crate::core::Instance> {
        // Mirror Java: create a temporary instance that uses this light as both primitive and shader
        // so rays that miss geometry can intersect and shade against the environment.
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

impl Shader for IBLLight {
    fn get_radiance(&self, state: &mut ShadingState) -> Color {
        if !state.include_lights() {
            return Color::BLACK;
        }
        let Some(ray) = state.ray() else { return Color::BLACK; };
        let dir = self.basis.untransform(&ray.direction());
        self.get_color(&dir)
    }

    fn scatter_photon(&self, _state: &mut ShadingState, _power: &Color) {
        // environment light does not scatter photons
    }
}
