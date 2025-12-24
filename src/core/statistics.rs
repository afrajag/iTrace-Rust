use crate::core::IntersectionState;
use crate::core::RayStatsSnapshot;
use crate::system::{Module, UI};

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Statistics {
    num_eye_rays: u64,
    num_shadow_rays: u64,
    num_reflection_rays: u64,
    num_glossy_rays: u64,
    num_refraction_rays: u64,
    num_rays: u64,
    num_pixels: u64,
    cache_hits: u64,
    cache_misses: u64,
    cache_sum_depth: u64,
    cache_num_caches: u64,
}

impl Statistics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn accumulate_state(&mut self, state: &IntersectionState) {
        self.num_eye_rays += state.num_eye_rays;
        self.num_shadow_rays += state.num_shadow_rays;
        self.num_reflection_rays += state.num_reflection_rays;
        self.num_glossy_rays += state.num_glossy_rays;
        self.num_refraction_rays += state.num_refraction_rays;
        self.num_rays += state.num_rays;
    }

    /// Override ray counters from the LightServer global counters.
    ///
    /// The bucket/progressive renderers only accumulate the per-thread primary-ray
    /// `IntersectionState`. Many secondary rays (shadow/reflection/refraction/glossy
    /// and GI gather) use pooled `IntersectionState`s and would otherwise be missing
    /// from this report.
    pub fn override_from_light_server(&mut self, snapshot: RayStatsSnapshot) {
        if snapshot.total_rays == 0 {
            return;
        }
        self.num_eye_rays = snapshot.eye_rays;
        self.num_shadow_rays = snapshot.shadow_rays;
        self.num_reflection_rays = snapshot.reflection_rays;
        self.num_glossy_rays = snapshot.glossy_rays;
        self.num_refraction_rays = snapshot.refraction_rays;
        self.num_rays = snapshot.total_rays;
    }

    pub fn set_resolution(&mut self, w: i32, h: i32) {
        self.num_pixels = (w as u64) * (h as u64);
    }

    pub fn accumulate_cache(&mut self, hits: u64, misses: u64, sum_depth: u64, num_caches: u64) {
        self.cache_hits += hits;
        self.cache_misses += misses;
        self.cache_sum_depth += sum_depth;
        self.cache_num_caches += num_caches;
    }

    pub fn accumulate_cache_from(&mut self, cache: &crate::core::ShadingCache) {
        self.cache_hits += cache.hits;
        self.cache_misses += cache.misses;
        self.cache_sum_depth += cache.sum_depth;
        self.cache_num_caches += cache.num_caches;
    }

    pub fn display(&self) {
        self.display_named("Raytracing stats");
    }

    pub fn display_named(&self, title: &str) {
        UI::print_info(Module::SCENE, format!("{}:", title));
        UI::print_info(Module::SCENE, "  * Rays traced:              (per pixel) (per eye ray) (percentage)".to_string());
        self.print_ray_type_stats("eye", self.num_eye_rays);
        self.print_ray_type_stats("shadow", self.num_shadow_rays);
        self.print_ray_type_stats("reflection", self.num_reflection_rays);
        self.print_ray_type_stats("glossy", self.num_glossy_rays);
        self.print_ray_type_stats("refraction", self.num_refraction_rays);
        let other = self
            .num_rays
            .saturating_sub(self.num_eye_rays + self.num_shadow_rays + self.num_reflection_rays + self.num_glossy_rays + self.num_refraction_rays);
        self.print_ray_type_stats("other", other);
        self.print_ray_type_stats("total", self.num_rays);

        if self.cache_hits + self.cache_misses > 0 {
            UI::print_info(Module::LIGHT, format!("Shading cache stats:"));
            UI::print_info(Module::LIGHT, format!("  * Lookups:             {}", self.cache_hits + self.cache_misses));
            UI::print_info(Module::LIGHT, format!("  * Hits:                {}", self.cache_hits));
            UI::print_info(Module::LIGHT, format!("  * Hit rate:            {}%", (100 * self.cache_hits) / (self.cache_hits + self.cache_misses)));
            let avg_depth = if self.cache_num_caches > 0 {
                (self.cache_sum_depth as f64) / (self.cache_num_caches as f64)
            } else {
                0.0
            };
            UI::print_info(Module::LIGHT, format!("  * Average cache depth: {:.2}", avg_depth));
        }
    }

    fn print_ray_type_stats(&self, name: &str, n: u64) {
        if n == 0 {
            return;
        }
        let per_pixel = if self.num_pixels > 0 {
            n as f64 / self.num_pixels as f64
        } else {
            0.0
        };
        let per_eye = if self.num_eye_rays > 0 {
            n as f64 / self.num_eye_rays as f64
        } else {
            0.0
        };
        let perc = if self.num_rays > 0 {
            (n as f64 * 100.0) / self.num_rays as f64
        } else {
            0.0
        };
        UI::print_info(
            Module::SCENE,
            format!("      {:<10}  {:>11}   {:>7.2}      {:>7.2}      {:>6.2}%", name, n, per_pixel, per_eye, perc),
        );
    }
}
