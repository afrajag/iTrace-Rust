use std::cell::Cell;
use std::sync::OnceLock;

thread_local! {
    static TRACE_PROBE_ACTIVE: Cell<bool> = const { Cell::new(false) };
    static SHADOW_PROBE_REMAINING: Cell<i32> = const { Cell::new(0) };
    static SHADOW_PROBE_INDEX: Cell<i32> = const { Cell::new(0) };
}

static PROBE_PIXEL: OnceLock<Option<(i32, i32)>> = OnceLock::new();
static PROBE_SHADOW_ENABLED: OnceLock<bool> = OnceLock::new();
static PROBE_SHADOW_PICK: OnceLock<Option<i32>> = OnceLock::new();
static PROBE_SHADOW_TRACE: OnceLock<bool> = OnceLock::new();

pub fn probe_pixel_from_env() -> Option<(i32, i32)> {
    *PROBE_PIXEL.get_or_init(|| {
        let s = std::env::var("ITRACE_PROBE_PIXEL").ok()?;
        let mut it = s.split(',');
        let x = it.next()?.trim().parse::<i32>().ok()?;
        let y = it.next()?.trim().parse::<i32>().ok()?;
        Some((x, y))
    })
}

pub fn probe_shadow_enabled() -> bool {
    *PROBE_SHADOW_ENABLED.get_or_init(|| {
        std::env::var("ITRACE_PROBE_SHADOW")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    })
}

pub fn probe_shadow_pick() -> Option<i32> {
    *PROBE_SHADOW_PICK.get_or_init(|| {
        let s = std::env::var("ITRACE_PROBE_SHADOW_PICK").ok()?;
        s.trim().parse::<i32>().ok()
    })
}

pub fn probe_shadow_trace_enabled() -> bool {
    *PROBE_SHADOW_TRACE.get_or_init(|| {
        std::env::var("ITRACE_PROBE_SHADOW_TRACE")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    })
}

pub fn shadow_probe_next_index() -> i32 {
    SHADOW_PROBE_INDEX.with(|c| {
        let i = c.get();
        c.set(i + 1);
        i
    })
}

pub fn set_trace_probe_active(active: bool) {
    TRACE_PROBE_ACTIVE.with(|c| c.set(active));
}

pub fn trace_probe_active() -> bool {
    TRACE_PROBE_ACTIVE.with(|c| c.get())
}

pub fn shadow_probe_consume() -> bool {
    SHADOW_PROBE_REMAINING.with(|c| {
        let n = c.get();
        if n <= 0 {
            return false;
        }
        c.set(n - 1);
        true
    })
}

pub struct ShadowProbeGuard {
    prev_remaining: i32,
}

impl ShadowProbeGuard {
    pub fn activate(limit: i32) -> Self {
        let prev_remaining = SHADOW_PROBE_REMAINING.with(|c| {
            let prev = c.get();
            c.set(limit.max(0));
            prev
        });
        // Reset per-shading shadow sample index counter.
        SHADOW_PROBE_INDEX.with(|c| c.set(0));
        Self { prev_remaining }
    }
}

impl Drop for ShadowProbeGuard {
    fn drop(&mut self) {
        SHADOW_PROBE_REMAINING.with(|c| c.set(self.prev_remaining));
    }
}

pub struct TraceProbeGuard {
    was_active: bool,
}

impl TraceProbeGuard {
    pub fn activate() -> Self {
        let was_active = trace_probe_active();
        set_trace_probe_active(true);
        Self { was_active }
    }
}

impl Drop for TraceProbeGuard {
    fn drop(&mut self) {
        set_trace_probe_active(self.was_active);
    }
}
