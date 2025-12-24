use std::cell::RefCell;
use std::sync::Arc;
use std::sync::OnceLock;

use crate::core::{GIEngine, Instance, IntersectionState, LightServer, Modifier, Shader};
use crate::core::primitive::TriangleMesh;
use crate::core::ray::Ray;
use crate::math::{Matrix4, OrthoNormalBasis, Point2, Point3, Vector3};
use crate::image::Color;
use crate::core::light_sample::LightSample;
use crate::math::qmc;
use crate::core::PhotonStore;
use crate::core::Options;
use std::f64::consts::PI;

static MIN_BIAS: OnceLock<f32> = OnceLock::new();

#[inline]
fn ulp_abs(x: f32) -> f32 {
    // Java uses Math.ulp(abs(x)) for biasing; emulate Float ulp.
    let ax = x.abs();
    if !ax.is_finite() {
        return 0.0;
    }
    if ax == 0.0 {
        // Java: Math.ulp(0.0f) == Float.MIN_VALUE (smallest positive subnormal).
        return f32::from_bits(1);
    }
    let bits = ax.to_bits();
    // For positive finite values, the next representable float has bits+1.
    let next = f32::from_bits(bits + 1);
    next - ax
}

thread_local! {
    // Reuse the direct-light sample buffer across rays to avoid per-hit allocations.
    // This is safe for recursion because each ShadingState owns its Vec and returns it on Drop.
    static LIGHT_SAMPLE_VEC_POOL: RefCell<Vec<Vec<LightSample>>> = RefCell::new(Vec::new());
}

const MAX_POOLED_LIGHT_SAMPLE_CAPACITY: usize = 4096;

#[inline]
fn take_light_sample_vec() -> Vec<LightSample> {
    LIGHT_SAMPLE_VEC_POOL
        .with(|pool| pool.borrow_mut().pop())
        .unwrap_or_else(Vec::new)
}

#[derive(Debug)]
struct LightSampleBuffer {
    vec: Vec<LightSample>,
    pooled: bool,
}

impl Default for LightSampleBuffer {
    fn default() -> Self {
        Self { vec: Vec::new(), pooled: false }
    }
}

impl Clone for LightSampleBuffer {
    fn clone(&self) -> Self {
        // Cloned shading states should not return their buffers to the pool:
        // the clone allocates a fresh Vec anyway, and pooling those would grow
        // the pool unbounded if clones happen in hot paths.
        Self { vec: self.vec.clone(), pooled: false }
    }
}

impl Drop for LightSampleBuffer {
    fn drop(&mut self) {
        if !self.pooled {
            return;
        }
        self.vec.clear();
        if self.vec.capacity() <= MAX_POOLED_LIGHT_SAMPLE_CAPACITY {
            let v = std::mem::take(&mut self.vec);
            LIGHT_SAMPLE_VEC_POOL.with(|pool| pool.borrow_mut().push(v));
        }
    }
}

impl LightSampleBuffer {
    #[inline]
    fn new_pooled() -> Self {
        Self { vec: take_light_sample_vec(), pooled: true }
    }

    #[inline]
    fn clear(&mut self) {
        self.vec.clear();
    }

    #[inline]
    fn push(&mut self, sample: LightSample) {
        self.vec.push(sample);
    }

    #[inline]
    fn as_slice(&self) -> &[LightSample] {
        &self.vec
    }

    #[inline]
    fn capacity(&self) -> usize {
        self.vec.capacity()
    }

    #[inline]
    fn reserve_exact(&mut self, additional: usize) {
        self.vec.reserve_exact(additional)
    }
}

impl<'a> IntoIterator for &'a LightSampleBuffer {
    type Item = &'a LightSample;
    type IntoIter = std::slice::Iter<'a, LightSample>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.vec.iter()
    }
}

impl<'a> IntoIterator for &'a mut LightSampleBuffer {
    type Item = &'a mut LightSample;
    type IntoIter = std::slice::IterMut<'a, LightSample>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.vec.iter_mut()
    }
}

/// Minimal shading state capturing intersection context. To be expanded with full shading data.
#[derive(Clone, Default)]
pub struct ShadingState {
    instance: *const Instance,
    modifier: Option<Arc<dyn Modifier>>,
    shader: Option<Arc<dyn Shader>>,
    ray: Option<Ray>,
    point: Option<Point3>,
    normal: Option<Vector3>,
    geo_normal: Option<Vector3>,
    basis: Option<OrthoNormalBasis>,
    tex: Option<Point2>,
    o2w: Option<Matrix4>,
    w2o: Option<Matrix4>,
    // Hot-path optimization: avoid `Arc::clone()` on every bounce.
    //
    // Root/primary shading states may *own* Arcs to keep these objects alive.
    // Bounce states and internal gather states generally only need raw pointers.
    scene_owner: Option<Arc<crate::core::Scene>>,
    scene_ptr: Option<*const crate::core::Scene>,
    light_server_owner: Option<Arc<LightServer>>, // needed for spawning secondary rays
    light_server_ptr: Option<*const LightServer>,
    gi_engine_owner: Option<Arc<dyn GIEngine>>, // optional GI provider if no LightServer is attached
    gi_engine_ptr: Option<*const dyn GIEngine>,
    photon_map: Option<*mut dyn PhotonStore>,
    result: Color,
    samples: LightSampleBuffer,
    u: f32,
    v: f32,
    w: f32,
    time: f32,
    primitive_id: i32,
    behind: bool,
    cos_nd: f32,
    diffuse_depth: i32,
    reflection_depth: i32,
    refraction_depth: i32,
    include_lights: bool,
    include_specular: bool,
    include_gi: bool,
    rx: f32,
    ry: f32,
    bias: f32,
    qmc_i: i32,
    qmc_d: i32,
    qmc_d0i: f64,
    qmc_d1i: f64,
    // If present, points at the per-thread IntersectionState currently driving this shading.
    // This enables Java-parity behavior (reuse the same istate for secondary rays) and avoids
    // the overhead of pushing/popping from the per-thread pool.
    //
    // Safety invariant: this pointer must only be set when it refers to a long-lived
    // IntersectionState owned by the renderer thread (NOT a pooled temporary).
    istate_ptr: Option<*mut IntersectionState>,
}

impl std::fmt::Debug for ShadingState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShadingState")
            .field("has_instance", &(!self.instance.is_null()))
            .field("has_modifier", &self.modifier.is_some())
            .field("has_shader", &self.shader.is_some())
            .field("has_ray", &self.ray.is_some())
            .field("point", &self.point)
            .field("normal", &self.normal)
            .field("geo_normal", &self.geo_normal)
            .field("u", &self.u)
            .field("v", &self.v)
            .field("w", &self.w)
            .field("time", &self.time)
            .field("primitive_id", &self.primitive_id)
            .finish()
    }
}

impl ShadingState {
    pub fn init(options: &mut Options) {
        let bias = options.get_float("bias", 0.001);
        let _ = MIN_BIAS.set(bias).ok();
    }

    pub fn from_intersection(intersection: &crate::core::IntersectionState, instance: *const Instance, ray: Ray) -> Self {
        let (o2w, w2o) = if instance.is_null() {
            (None, None)
        } else {
            // Safety: `instance` originates from the scene's owned instance list.
            let inst = unsafe { &*instance };
            (
                Some(inst.object_to_world(intersection.time())),
                Some(inst.world_to_object(intersection.time())),
            )
        };
        Self {
            instance,
            modifier: None,
            shader: None,
            ray: Some(ray),
            point: None,
            normal: None,
            geo_normal: None,
            basis: None,
            tex: None,
            o2w,
            w2o,
            scene_owner: None,
            scene_ptr: None,
            light_server_owner: None,
            light_server_ptr: None,
            gi_engine_owner: None,
            gi_engine_ptr: None,
            photon_map: None,
            result: Color::BLACK,
            samples: LightSampleBuffer::new_pooled(),
            u: intersection.u,
            v: intersection.v,
            w: intersection.w,
            time: intersection.time(),
            primitive_id: intersection.id,
            behind: false,
            cos_nd: 0.0,
            diffuse_depth: 0,
            reflection_depth: 0,
            refraction_depth: 0,
            include_lights: true,
            include_specular: true,
            include_gi: true,
            rx: 0.0,
            ry: 0.0,
            bias: *MIN_BIAS.get_or_init(|| 0.001),
            qmc_i: 0,
            qmc_d: 0,
            qmc_d0i: 0.0,
            qmc_d1i: 0.0,
            istate_ptr: None,
        }
    }

    pub fn from_intersection_mut(intersection: &mut crate::core::IntersectionState, instance: *const Instance, ray: Ray) -> Self {
        let mut s = Self::from_intersection(intersection, instance, ray);
        s.istate_ptr = Some(intersection as *mut crate::core::IntersectionState);
        s
    }

    pub fn create_diffuse_bounce_state(previous: &ShadingState, ray: Ray, i: i32) -> ShadingState {
        let mut s = ShadingState::from_previous(previous, ray, i, 2);
        s.diffuse_depth += 1;
        s
    }

    pub fn create_glossy_bounce_state(previous: &ShadingState, ray: Ray, i: i32) -> ShadingState {
        let mut s = ShadingState::from_previous(previous, ray, i, 2);
        s.include_lights = false;
        s.include_specular = false;
        s.reflection_depth += 1;
        s
    }

    pub fn create_reflection_bounce_state(previous: &ShadingState, ray: Ray, i: i32) -> ShadingState {
        let mut s = ShadingState::from_previous(previous, ray, i, 2);
        s.reflection_depth += 1;
        s
    }

    pub fn create_refraction_bounce_state(previous: &ShadingState, ray: Ray, i: i32) -> ShadingState {
        let mut s = ShadingState::from_previous(previous, ray, i, 2);
        s.refraction_depth += 1;
        s
    }

    pub fn create_final_gather_state(previous: &ShadingState, ray: Ray, i: i32) -> ShadingState {
        let mut s = ShadingState::from_previous(previous, ray, i, 2);
        s.diffuse_depth += 1;
        s.include_lights = false;
        s.include_specular = false;
        s
    }

    fn from_previous(previous: &ShadingState, ray: Ray, i: i32, d: i32) -> ShadingState {
        let mut s = ShadingState::default();
        s.samples = LightSampleBuffer::new_pooled();
        s.instance = previous.instance;
        s.ray = Some(ray);
        s.u = previous.u;
        s.v = previous.v;
        s.w = previous.w;
        s.time = previous.time;
        s.primitive_id = previous.primitive_id;
        s.o2w = previous.o2w;
        s.w2o = previous.w2o;
        s.diffuse_depth = previous.diffuse_depth;
        s.reflection_depth = previous.reflection_depth;
        s.refraction_depth = previous.refraction_depth;
        s.rx = previous.rx;
        s.ry = previous.ry;
        s.include_lights = previous.include_lights;
        s.include_specular = previous.include_specular;
        s.include_gi = previous.include_gi;
        // Java resets bias to minBias for every new shading state; faceforward() recomputes
        // the final bias based on the new hit point's ulp.
        s.bias = *MIN_BIAS.get_or_init(|| 0.001);
        // Avoid `Arc::clone()` churn: inherit only pointers.
        s.scene_ptr = previous.scene_ptr;
        s.light_server_ptr = previous.light_server_ptr;
        s.gi_engine_ptr = previous.gi_engine_ptr;
        s.photon_map = previous.photon_map;
        s.result = previous.result;
        s.qmc_i = previous.qmc_i + i;
        s.qmc_d = previous.qmc_d + d;
        s.qmc_d0i = qmc::halton(s.qmc_d as usize, s.qmc_i);
        s.qmc_d1i = qmc::halton((s.qmc_d + 1) as usize, s.qmc_i);
        s.istate_ptr = previous.istate_ptr;
        s
    }

    #[inline]
    pub(crate) fn with_istate_mut<R>(&self, f: impl FnOnce(&mut IntersectionState) -> R) -> Option<R> {
        self.istate_ptr.map(|p| {
            // Safety: see `istate_ptr` invariant.
            unsafe { f(&mut *p) }
        })
    }

    #[inline]
    pub fn instance_ptr(&self) -> *const Instance {
        self.instance
    }

    #[inline]
    pub fn instance(&self) -> Option<&Instance> {
        if self.instance.is_null() {
            None
        } else {
            // Safety: `instance` originates from the scene's owned instance list.
            Some(unsafe { &*self.instance })
        }
    }

    pub fn set_modifier(&mut self, modifier: Option<Arc<dyn Modifier>>) {
        self.modifier = modifier;
    }

    pub fn modifier(&self) -> Option<&Arc<dyn Modifier>> {
        self.modifier.as_ref()
    }

    pub fn set_shader(&mut self, shader: Option<Arc<dyn Shader>>) {
        self.shader = shader;
    }

    pub fn shader(&self) -> Option<&Arc<dyn Shader>> {
        self.shader.as_ref()
    }

    pub fn set_ray(&mut self, ray: Ray) {
        self.ray = Some(ray);
    }

    pub fn set_qmc(&mut self, i: i32, d: i32) {
        self.qmc_i = i;
        self.qmc_d = d;
        self.qmc_d0i = qmc::halton(self.qmc_d as usize, self.qmc_i);
        self.qmc_d1i = qmc::halton((self.qmc_d + 1) as usize, self.qmc_i);
    }

    pub fn ray(&self) -> Option<&Ray> {
        self.ray.as_ref()
    }

    /// Owned scene handle (present on root states, absent on most bounce states).
    pub fn scene(&self) -> Option<&Arc<crate::core::Scene>> { self.scene_owner.as_ref() }

    /// Borrowed scene reference (available whenever `scene_ptr` is set).
    #[inline]
    pub fn scene_ref(&self) -> Option<&crate::core::Scene> {
        if let Some(p) = self.scene_ptr {
            // Safety: pointer originates from an owned `Arc<Scene>` held by the renderer.
            Some(unsafe { &*p })
        } else {
            self.scene_owner.as_deref()
        }
    }

    #[inline]
    pub fn scene_ptr(&self) -> Option<*const crate::core::Scene> { self.scene_ptr }

    /// Owned light server handle (present on root states, absent on most bounce states).
    pub fn light_server(&self) -> Option<&Arc<LightServer>> { self.light_server_owner.as_ref() }

    #[inline]
    pub fn light_server_ref(&self) -> Option<&LightServer> {
        if let Some(p) = self.light_server_ptr {
            // Safety: pointer originates from an owned `Arc<LightServer>` held by the renderer.
            Some(unsafe { &*p })
        } else {
            self.light_server_owner.as_deref()
        }
    }

    #[inline]
    pub fn light_server_ptr(&self) -> Option<*const LightServer> { self.light_server_ptr }

    /// Owned GI engine handle (optional; mostly unused when a LightServer is attached).
    pub fn gi_engine_arc(&self) -> Option<&Arc<dyn GIEngine>> { self.gi_engine_owner.as_ref() }

    #[inline]
    pub fn gi_engine_ref(&self) -> Option<&dyn GIEngine> {
        if let Some(p) = self.gi_engine_ptr {
            // Safety: pointer originates from an `Arc<dyn GIEngine>` owned by the LightServer.
            Some(unsafe { &*p })
        } else {
            self.gi_engine_owner.as_deref()
        }
    }

    #[inline]
    pub fn gi_engine_ptr(&self) -> Option<*const dyn GIEngine> { self.gi_engine_ptr }

    pub fn qmc_i(&self) -> i32 { self.qmc_i }

    pub fn qmc_d(&self) -> i32 { self.qmc_d }

    pub fn set_point(&mut self, p: Point3) {
        self.point = Some(p);
    }

    pub fn point(&self) -> Option<&Point3> {
        self.point.as_ref()
    }

    pub fn texcoord(&self) -> Option<&Point2> { self.tex.as_ref() }

    /// Alias mirroring Java's getUV accessor.
    pub fn uv(&self) -> Option<&Point2> { self.tex.as_ref() }

    /// Set interpolated texture coordinates for the current hit, mirroring Java's setTexcoord.
    pub fn set_texcoord(&mut self, u: f32, v: f32) {
        self.tex = Some(Point2::new(u, v));
    }

    pub fn set_normal(&mut self, n: Vector3) {
        self.normal = Some(n);
    }

    pub fn normal(&self) -> Option<&Vector3> {
        self.normal.as_ref()
    }

    pub fn set_geo_normal(&mut self, n: Vector3) {
        self.geo_normal = Some(n);
    }

    pub fn set_o2w(&mut self, m: Matrix4) { self.o2w = Some(m); }
    pub fn set_w2o(&mut self, m: Matrix4) { self.w2o = Some(m); }

    pub fn set_scene(&mut self, scene: Arc<crate::core::Scene>) {
        self.scene_ptr = Some(Arc::as_ptr(&scene));
        self.scene_owner = Some(scene);
    }

    #[inline]
    pub fn set_scene_ptr(&mut self, scene: Option<*const crate::core::Scene>) {
        self.scene_ptr = scene;
    }

    pub fn set_light_server(&mut self, server: Arc<LightServer>) {
        self.light_server_ptr = Some(Arc::as_ptr(&server));
        self.light_server_owner = Some(server);
    }

    #[inline]
    pub fn set_light_server_ptr(&mut self, server: Option<*const LightServer>) {
        self.light_server_ptr = server;
    }

    pub fn set_gi_engine(&mut self, gi: Option<Arc<dyn GIEngine>>) {
        self.gi_engine_ptr = gi.as_ref().map(|a| Arc::as_ptr(a));
        self.gi_engine_owner = gi;
    }

    #[inline]
    pub fn set_gi_engine_ptr(&mut self, gi: Option<*const dyn GIEngine>) {
        self.gi_engine_ptr = gi;
    }

    pub fn set_photon_map(&mut self, map: *mut dyn PhotonStore) {
        self.photon_map = Some(map);
    }

    pub fn set_raster(&mut self, rx: f32, ry: f32) {
        self.rx = rx;
        self.ry = ry;
    }

    pub fn set_result(&mut self, c: Color) {
        self.result = c;
    }

    pub fn result(&self) -> Color {
        self.result
    }

    /// Convenience to shade this state via the attached light server, mirroring Java's `shade()` helper.
    pub fn shade(&self) -> Color {
        if let Some(server) = self.light_server_ref() {
            server.shade_hit(self.clone(), None).map(|s| s.result()).unwrap_or(Color::BLACK)
        } else {
            Color::BLACK
        }
    }

    /// Add a computed light sample to this shading state.
    pub fn add_sample(&mut self, sample: LightSample) {
        self.samples.push(sample);
    }

    /// Access accumulated light samples (if needed by integrators).
    pub fn samples(&self) -> &[LightSample] {
        self.samples.as_slice()
    }

    pub fn set_basis(&mut self, b: OrthoNormalBasis) {
        self.basis = Some(b);
    }

    pub fn basis(&self) -> Option<&OrthoNormalBasis> {
        self.basis.as_ref()
    }

    pub fn geo_normal(&self) -> Option<&Vector3> {
        self.geo_normal.as_ref()
    }

    pub fn u(&self) -> f32 { self.u }
    pub fn v(&self) -> f32 { self.v }
    pub fn w(&self) -> f32 { self.w }
    pub fn time(&self) -> f32 { self.time }
    pub fn primitive_id(&self) -> i32 { self.primitive_id }

    pub fn correct_shading_normal(&mut self) {
        if let (Some(n), Some(ng)) = (self.normal.as_mut(), self.geo_normal.as_ref()) {
            if Vector3::dot(n, ng) < 0.0 {
                n.negate();
                if let Some(b) = self.basis.as_mut() {
                    b.flip_w();
                }
            }
        }
    }

    pub fn faceforward(&mut self) {
        if let (Some(ray), Some(ng)) = (self.ray.as_ref(), self.geo_normal.as_mut()) {
            let mut n_flip = false;
            if ray.dot_components(ng.x, ng.y, ng.z) >= 0.0 {
                ng.negate();
                n_flip = true;
                self.behind = true;
            }
            if let Some(n) = self.normal.as_mut() {
                if n_flip {
                    n.negate();
                    if let Some(b) = self.basis.as_mut() {
                        b.flip_w();
                    }
                }
                self.cos_nd = (-ray.dot_components(n.x, n.y, n.z)).max(0.0);
            }
            if let Some(p) = self.point.as_mut() {
                let bias = {
                    let ax = ng.x.abs();
                    let ay = ng.y.abs();
                    let az = ng.z.abs();
                    if ax > ay && ax > az {
                        (25.0 * ulp_abs(p.x)).max(self.bias)
                    } else if ay > az {
                        (25.0 * ulp_abs(p.y)).max(self.bias)
                    } else {
                        (25.0 * ulp_abs(p.z)).max(self.bias)
                    }
                };
                self.bias = bias;
                p.x += bias * ng.x;
                p.y += bias * ng.y;
                p.z += bias * ng.z;
            }
        }
    }

    pub fn cos_nd(&self) -> f32 { self.cos_nd }
    pub fn is_behind(&self) -> bool { self.behind }

    pub fn diffuse_depth(&self) -> i32 { self.diffuse_depth }
    pub fn reflection_depth(&self) -> i32 { self.reflection_depth }
    pub fn refraction_depth(&self) -> i32 { self.refraction_depth }
    pub fn include_lights(&self) -> bool { self.include_lights }
    pub fn include_specular(&self) -> bool { self.include_specular }
    pub fn include_gi(&self) -> bool { self.include_gi }
    pub fn raster_xy(&self) -> (f32, f32) { (self.rx, self.ry) }

    /// Pixel raster x coordinate convenience accessor (parity with Java's getRasterX).
    pub fn raster_x(&self) -> f32 { self.rx }

    /// Pixel raster y coordinate convenience accessor (parity with Java's getRasterY).
    pub fn raster_y(&self) -> f32 { self.ry }
    pub fn bias(&self) -> f32 { self.bias }
    pub fn depth(&self) -> i32 { self.diffuse_depth + self.reflection_depth + self.refraction_depth }

    pub fn set_include_lights(&mut self, v: bool) { self.include_lights = v; }

    pub fn set_include_specular(&mut self, v: bool) { self.include_specular = v; }

    pub fn set_include_gi(&mut self, v: bool) { self.include_gi = v; }

    pub fn set_bias_value(&mut self, v: f32) { self.bias = v; }

    pub fn set_diffuse_depth(&mut self, v: i32) { self.diffuse_depth = v; }

    pub fn set_reflection_depth(&mut self, v: i32) { self.reflection_depth = v; }

    pub fn set_refraction_depth(&mut self, v: i32) { self.refraction_depth = v; }

    pub fn init_light_samples(&mut self) {
        self.samples.clear();
        if let Some(server_ptr) = self.light_server_ptr() {
            // Avoid borrowing `self` immutably while mutating `self.samples`.
            // Safety: pointer (if present) originates from an `Arc` stored in the root shading state.
            let desired = unsafe { (&*server_ptr).num_light_samples() };
            let cap = self.samples.capacity();
            if desired > cap {
                self.samples.reserve_exact(desired - cap);
            }
            unsafe { (&*server_ptr).init_light_samples(self) };
        } else if let Some(scene) = self.scene_ref() {
            // Avoid holding an immutable borrow of `scene` across `get_samples(&mut self)`.
            let lights: Vec<_> = scene.lights().iter().cloned().collect();
            for l in lights {
                l.get_samples(self);
            }
        }
    }

    pub fn init_caustic_samples(&mut self) {
        if let Some(server_ptr) = self.light_server_ptr() {
            // Safety: pointer (if present) originates from an `Arc` stored in the root shading state.
            unsafe { (&*server_ptr).init_caustic_samples(self) };
        }
    }

    pub fn trace_shadow(&self, _ray: &Ray) -> crate::image::Color {
        let mut ray = *_ray;

        if let (Some(scene), Some(server)) = (self.scene_ref(), self.light_server_ref()) {
            if let Some(c) = self.with_istate_mut(|istate| {
                istate.set_time(self.time);
                istate.reset_hit_fields();
                server.trace_shadow(scene, ray, istate)
            }) {
                c
            } else {
                LightServer::with_pooled_istate(|istate| {
                    istate.set_time(self.time);
                    server.trace_shadow(scene, ray, istate)
                })
            }
        } else if let Some(scene) = self.scene_ref() {
            let mut istate = IntersectionState::new();
            istate.set_time(self.time);
            scene.trace_shadow(&mut ray, &mut istate)
        } else {
            // No scene means no occlusion.
            crate::image::Color::BLACK
        }
    }

    pub fn trace_reflection(&self, ray: Ray, i: i32) -> Color {
        // Match Java: reflection rays originate from `state.getPoint()` which is already
        // biased in `faceforward()`. No additional offset is applied here.
        let ray = ray;
        if let (Some(scene), Some(server)) = (self.scene_ref(), self.light_server_ref()) {
            server.trace_reflection(scene, self, ray, i)
        } else {
            Color::BLACK
        }
    }

    pub fn trace_refraction(&self, mut ray: Ray, i: i32) -> Color {
        if let Some(n) = self.geo_normal() {
            ray.ox -= 2.0 * self.bias * n.x;
            ray.oy -= 2.0 * self.bias * n.y;
            ray.oz -= 2.0 * self.bias * n.z;
        }
        if let (Some(scene), Some(server)) = (self.scene_ref(), self.light_server_ref()) {
            server.trace_refraction(scene, self, ray, i)
        } else {
            Color::BLACK
        }
    }

    pub fn trace_glossy(&self, ray: Ray, i: i32) -> Color {
        // Match Java: glossy rays originate from `state.getPoint()` which is already
        // biased in `faceforward()`. No additional offset is applied here.
        if let (Some(scene), Some(server)) = (self.scene_ref(), self.light_server_ref()) {
            server.trace_glossy(scene, self, ray, i)
        } else {
            Color::BLACK
        }
    }

    pub fn trace_transparency(&self) -> Color {
        if let (Some(p), Some(ray)) = (self.point(), self.ray()) {
            return self.trace_refraction(Ray::from_point_dir(p, &Vector3::new(ray.dx, ray.dy, ray.dz)), 0);
        }
        Color::BLACK
    }

    /// Quasi-random helper mirroring Java's getRandom(j, dim, n).
    pub fn get_random(&self, j: i32, dim: i32, n: i32) -> f64 {
        match dim {
            0 => qmc::mod1(self.qmc_d0i + (j as f64 / n as f64)),
            1 => qmc::mod1(self.qmc_d1i + qmc::halton(0, j)),
            _ => qmc::mod1(qmc::halton((self.qmc_d + dim) as usize, self.qmc_i) + qmc::halton((dim - 1) as usize, j)),
        }
    }

    /// Quasi-random helper mirroring Java's `getRandom(j, dim)` (infinite sequence).
    ///
    /// This variant is intended for use when the number of samples `n` is not
    /// known ahead of time (e.g. adaptive sampling) and must match Java's
    /// dimension mapping exactly.
    pub fn get_random_inf(&self, j: i32, dim: i32) -> f64 {
        match dim {
            0 => qmc::mod1(self.qmc_d0i + qmc::halton(0, j)),
            1 => qmc::mod1(self.qmc_d1i + qmc::halton(1, j)),
            _ => qmc::mod1(qmc::halton((self.qmc_d + dim) as usize, self.qmc_i) + qmc::halton(dim as usize, j)),
        }
    }

    pub fn occlusion(&mut self, samples: i32, max_dist: f32, bright: Color, dark: Color) -> Color {
        let Some(n) = self.normal.clone() else { return bright; };
        self.faceforward();
        let onb = self.basis.clone().unwrap_or_else(|| OrthoNormalBasis::make_from_w(&n));
        let mut wv = Vector3::default();
        let mut result = Color::BLACK;
        for i in 0..samples {
            let xi = self.get_random(i, 0, samples) as f32;
            let xj = self.get_random(i, 1, samples) as f32;
            let phi = (2.0 * PI as f64 * xi as f64) as f32;
            let cos_phi = phi.cos();
            let sin_phi = phi.sin();
            let sin_theta = xj.sqrt();
            let cos_theta = (1.0 - xj).sqrt();
            wv.x = cos_phi * sin_theta;
            wv.y = sin_phi * sin_theta;
            wv.z = cos_theta;
            let mut dir = Vector3::default();
            onb.transform_into(&wv, &mut dir);
            if let Some(p) = self.point.clone() {
                let mut r = Ray::from_point_dir(&p, &dir);
                r.set_max(max_dist);
                let opacity = self.trace_shadow(&r);
                let mut blended = Color::BLACK;
                Color::blend_mask(&bright, &dark, &opacity, &mut blended);
                result.add(&blended);
            }
        }
        *result.scale(1.0 / samples as f32)
    }

    /// Convenience occlusion with default bright (white) and dark (black) colors.
    pub fn occlusion_simple(&mut self, samples: i32, max_dist: f32) -> Color {
        self.occlusion(samples, max_dist, Color::WHITE, Color::BLACK)
    }

    pub fn diffuse(&self, diff: Color) -> Color {
        let mut lr = Color::BLACK;
        if diff.is_black() {
            return lr;
        }
        if let Some(n) = self.normal() {
            for s in &self.samples {
                if !s.is_valid() {
                    continue;
                }
                let cos_nl = s.dot(n);
                if let Some(ld) = s.diffuse_radiance() {
                    lr.madd(cos_nl, ld);
                }
            }
        }
        lr.add(&self.get_irradiance(&diff));
        *lr.mul(&diff).scale(1.0 / std::f32::consts::PI)
    }

    pub fn specular_phong(&self, spec: Color, power: f32, num_rays: i32) -> Color {
        let mut lr = Color::BLACK;
        if !self.include_specular || spec.is_black() {
            return lr;
        }
        let (Some(n), Some(ray)) = (self.normal(), self.ray()) else { return lr; };
        let dn = 2.0 * self.cos_nd;
        let ref_dir = Vector3::new(dn * n.x + ray.dx, dn * n.y + ray.dy, dn * n.z + ray.dz);
        for s in &self.samples {
            let cos_nl = s.dot(n);
            let cos_lr = s.dot(&ref_dir);
            if cos_lr > 0.0 {
                if let Some(ls) = s.specular_radiance() {
                    // Java: (float) Math.pow(cosLR, power)
                    let phong = (cos_lr as f64).powf(power as f64) as f32;
                    lr.madd(cos_nl * phong, ls);
                }
            }
        }
        if num_rays > 0 {
            let num_samples = if self.depth() == 0 { num_rays } else { 1 };
            let onb = OrthoNormalBasis::make_from_w(&ref_dir);
            let mul = (2.0 * std::f32::consts::PI / (power + 1.0)) / num_samples as f32;
            for i in 0..num_samples {
                // Match Java's precision model:
                // r1,r2 are double; exponent is computed in float; pow/sqrt/cos/sin use double;
                // intermediate results are cast to float before being stored.
                let r1 = self.get_random(i, 0, num_samples);
                let r2 = self.get_random(i, 1, num_samples);
                let u = 2.0 * std::f64::consts::PI * r1;
                let exp_f = 1.0f32 / (power + 1.0);
                let s_f = r2.powf(exp_f as f64) as f32;
                let s = s_f as f64;
                let s1_f = (1.0f64 - s * s).sqrt() as f32;
                let s1 = s1_f as f64;
                let w = Vector3::new((u.cos() * s1) as f32, (u.sin() * s1) as f32, s_f);
                let mut w_world = Vector3::default();
                onb.transform_into(&w, &mut w_world);
                let wn = Vector3::dot(&w_world, n);
                if wn > 0.0 {
                    if let Some(p) = self.point.as_ref() {
                        lr.madd(wn * mul, &self.trace_glossy(Ray::from_point_dir(p, &w_world), i));
                    }
                }
            }
        }
        *lr.mul(&spec).scale((power + 2.0) / (2.0 * std::f32::consts::PI))
    }

    pub fn transform_object_to_world(&self, p: &Point3) -> Point3 {
        self.o2w.as_ref().map(|m| m.transform_p(p)).unwrap_or_else(|| p.clone())
    }

    pub fn transform_world_to_object(&self, p: &Point3) -> Point3 {
        self.w2o.as_ref().map(|m| m.transform_p(p)).unwrap_or_else(|| p.clone())
    }

    pub fn transform_normal_object_to_world(&self, n: &Vector3) -> Vector3 {
        self.w2o.as_ref().map(|m| m.transform_transpose_v(n)).unwrap_or_else(|| n.clone())
    }

    pub fn transform_normal_world_to_object(&self, n: &Vector3) -> Vector3 {
        self.o2w.as_ref().map(|m| m.transform_transpose_v(n)).unwrap_or_else(|| n.clone())
    }

    pub fn transform_vector_object_to_world(&self, v: &Vector3) -> Vector3 {
        self.o2w.as_ref().map(|m| m.transform_v(v)).unwrap_or_else(|| v.clone())
    }

    pub fn transform_vector_world_to_object(&self, v: &Vector3) -> Vector3 {
        self.w2o.as_ref().map(|m| m.transform_v(v)).unwrap_or_else(|| v.clone())
    }

    pub fn camera_to_world(&self) -> Matrix4 {
        if let Some(scene) = self.scene_ref() {
            if let Some(cam) = scene.camera() {
                return cam.camera_to_world(self.time);
            }
        }
        Matrix4::IDENTITY
    }

    pub fn world_to_camera(&self) -> Matrix4 {
        if let Some(scene) = self.scene_ref() {
            if let Some(cam) = scene.camera() {
                return cam.world_to_camera(self.time);
            }
        }
        Matrix4::IDENTITY
    }

    /// Retrieve triangle vertices in object space when the hit primitive is a triangle mesh.
    pub fn get_triangle_points(&self, out: &mut [Point3; 3]) -> bool {
        let Some(inst) = self.instance() else { return false; };
        let Some(geom) = inst.geometry() else { return false; };
        let Some(prims) = geom.get_primitive_list() else { return false; };
        if let Some(mesh) = prims.as_any().downcast_ref::<TriangleMesh>() {
            mesh.get_triangle_points(self.primitive_id, out);
            return true;
        }
        false
    }

    /// Trace a final gather ray, producing a shading state for indirect sampling.
    pub fn trace_final_gather(&self, ray: Ray, i: i32) -> Option<ShadingState> {
        let mut ray = ray;
        if let Some(ng) = self.geo_normal() {
            let side = if ray.dot_components(ng.x, ng.y, ng.z) >= 0.0 { 1.0 } else { -1.0 };
            ray.ox += side * 2.0 * self.bias * ng.x;
            ray.oy += side * 2.0 * self.bias * ng.y;
            ray.oz += side * 2.0 * self.bias * ng.z;
        } else if let Some(n) = self.normal() {
            let side = if ray.dot_components(n.x, n.y, n.z) >= 0.0 { 1.0 } else { -1.0 };
            ray.ox += side * 2.0 * self.bias * n.x;
            ray.oy += side * 2.0 * self.bias * n.y;
            ray.oz += side * 2.0 * self.bias * n.z;
        }

        if let (Some(scene), Some(server)) = (self.scene_ref(), self.light_server_ref()) {
            server.trace_final_gather(scene, self, ray, i)
        } else {
            None
        }
    }

    pub fn store_photon(&mut self, dir: &Vector3, power: &Color, diffuse: Color) {
        if let Some(map_ptr) = self.photon_map {
            unsafe {
                (*map_ptr).store(self, dir, power, &diffuse);
            }
        }
    }

    pub fn get_irradiance(&self, diffuse_reflectance: &Color) -> Color {
        if !self.include_gi {
            return Color::BLACK;
        }
        if let Some(server) = self.light_server_ref() {
            server.get_irradiance(self, diffuse_reflectance)
        } else if let Some(gi) = self.gi_engine_ref() {
            gi.get_irradiance(self, diffuse_reflectance)
        } else {
            Color::BLACK
        }
    }

    pub fn get_global_radiance(&self) -> Color {
        if !self.include_gi {
            return Color::BLACK;
        }
        if let Some(server) = self.light_server_ref() {
            server.get_global_radiance(self)
        } else if let Some(gi) = self.gi_engine_ref() {
            gi.get_global_radiance(self)
        } else {
            Color::BLACK
        }
    }

    pub fn trace_diffuse_photon(&mut self, ray: Ray, power: &Color) {
        if let (Some(scene), Some(server), Some(map_ptr)) = (self.scene_ref(), self.light_server_ref(), self.photon_map) {
            server.trace_diffuse_photon(scene, self, ray, power, map_ptr);
        }
    }

    pub fn trace_reflection_photon(&mut self, ray: Ray, power: &Color) {
        if let (Some(scene), Some(server), Some(map_ptr)) = (self.scene_ref(), self.light_server_ref(), self.photon_map) {
            server.trace_reflection_photon(scene, self, ray, power, map_ptr);
        }
    }

    pub fn trace_refraction_photon(&mut self, ray: Ray, power: &Color) {
        if let (Some(scene), Some(server), Some(map_ptr)) = (self.scene_ref(), self.light_server_ref(), self.photon_map) {
            server.trace_refraction_photon(scene, self, ray, power, map_ptr);
        }
    }
}
