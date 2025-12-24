use crate::core::Instance;

#[derive(Copy, Clone, Debug, Default)]
pub struct StackNode {
    pub node: i32,
    pub near: f32,
    pub far: f32,
}

#[derive(Clone)]
pub struct IntersectionState {
    pub time: f32,
    pub u: f32,
    pub v: f32,
    pub w: f32,
    pub instance: *const Instance,
    pub id: i32,
    pub current: *const Instance,
    pub num_eye_rays: u64,
    pub num_shadow_rays: u64,
    pub num_reflection_rays: u64,
    pub num_glossy_rays: u64,
    pub num_refraction_rays: u64,
    pub num_rays: u64,
}

// `IntersectionState` is used as a per-thread scratchpad during rendering.
// Some renderers move it back to the coordinating thread at the end to
// aggregate statistics. The raw instance pointers are never dereferenced
// across threads (they are only used to reconstruct an `Arc<Instance>` in
// the originating thread when building a `ShadingState`).
unsafe impl Send for IntersectionState {}

impl IntersectionState {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            u: 0.0,
            v: 0.0,
            w: 0.0,
            instance: std::ptr::null(),
            id: -1,
            current: std::ptr::null(),
            num_eye_rays: 0,
            num_shadow_rays: 0,
            num_reflection_rays: 0,
            num_glossy_rays: 0,
            num_refraction_rays: 0,
            num_rays: 0,
        }
    }

    #[inline]
    pub fn reset_hit_fields(&mut self) {
        self.instance = std::ptr::null();
        self.current = std::ptr::null();
        self.id = -1;
        self.u = 0.0;
        self.v = 0.0;
        self.w = 0.0;
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn set_time(&mut self, t: f32) {
        self.time = t;
    }

    pub fn hit(&self) -> bool {
        !self.instance.is_null()
    }

    #[inline]
    pub fn instance_ptr(&self) -> *const Instance {
        self.instance
    }

    pub fn set_intersection(&mut self, id: i32) {
        self.instance = self.current;
        self.id = id;
    }

    pub fn set_intersection_uv(&mut self, id: i32, u: f32, v: f32) {
        self.instance = self.current;
        self.id = id;
        self.u = u;
        self.v = v;
    }

    pub fn set_intersection_uvw(&mut self, id: i32, u: f32, v: f32, w: f32) {
        self.instance = self.current;
        self.id = id;
        self.u = u;
        self.v = v;
        self.w = w;
    }
}
