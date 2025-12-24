use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::core::RayStatsSnapshot;
use crate::system::{Module, UI};

// Lightweight, opt-in phase profiler.
//
// Enable with: `cargo run --release --features phase_timing -- ...`
//
// This is intentionally coarse-grained: the goal is to find the dominant hotspot
// (trace vs shading vs GI vs AA refinement), not to be a full profiler.

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    EyeTrace,
    ShadowTrace,
    ReflectionTrace,
    RefractionTrace,
    GlossyTrace,
    IStatePoolSetup,
    IStatePoolReturn,
    Shade,
    GIEngine,
    GIFinalGatherTrace,
    GIFinalGatherStateBuild,
    GIGatherCall,
    GISampleOverhead,
    GIGatherPrepare,
    GIGatherShade,
    AASample,
    AARefine,
}

impl Phase {
    const COUNT: usize = 17;

    fn idx(self) -> usize {
        match self {
            Phase::EyeTrace => 0,
            Phase::ShadowTrace => 1,
            Phase::ReflectionTrace => 2,
            Phase::RefractionTrace => 3,
            Phase::GlossyTrace => 4,
            Phase::IStatePoolSetup => 5,
            Phase::IStatePoolReturn => 6,
            Phase::Shade => 7,
            Phase::GIEngine => 8,
            Phase::GIFinalGatherTrace => 9,
            Phase::GIFinalGatherStateBuild => 10,
            Phase::GIGatherCall => 11,
            Phase::GISampleOverhead => 12,
            Phase::GIGatherPrepare => 13,
            Phase::GIGatherShade => 14,
            Phase::AASample => 15,
            Phase::AARefine => 16,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Phase::EyeTrace => "eye.trace",
            Phase::ShadowTrace => "shadow.trace",
            Phase::ReflectionTrace => "refl.trace",
            Phase::RefractionTrace => "refr.trace",
            Phase::GlossyTrace => "glossy.trace",
            Phase::IStatePoolSetup => "istate.pool.setup",
            Phase::IStatePoolReturn => "istate.pool.return",
            Phase::Shade => "shade",
            Phase::GIEngine => "gi.engine",
            Phase::GIFinalGatherTrace => "gi.final_gather.trace",
            Phase::GIFinalGatherStateBuild => "gi.final_gather.state_build",
            Phase::GIGatherCall => "gi.gather.call",
            Phase::GISampleOverhead => "gi.sample.overhead",
            Phase::GIGatherPrepare => "gi.gather.prepare",
            Phase::GIGatherShade => "gi.gather.shade",
            Phase::AASample => "aa.sample",
            Phase::AARefine => "aa.refine",
        }
    }
}

static NS_TOTAL: [AtomicU64; Phase::COUNT] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

static NS_EXCL: [AtomicU64; Phase::COUNT] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static NS_COUNT: [AtomicU64; Phase::COUNT] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

#[inline]
pub fn record(phase: Phase, elapsed: Duration) {
    let idx = phase.idx();
    NS_TOTAL[idx].fetch_add(elapsed.as_nanos() as u64, Ordering::Relaxed);
    NS_COUNT[idx].fetch_add(1, Ordering::Relaxed);
}

#[derive(Copy, Clone, Debug)]
struct Frame {
    phase: Phase,
    start: Instant,
    child_ns: u64,
}

thread_local! {
    static STACK: RefCell<Vec<Frame>> = RefCell::new(Vec::new());
}

pub struct ScopeGuard {
    phase: Phase,
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        STACK.with(|stack| {
            let mut stack = stack.borrow_mut();
            let frame = match stack.pop() {
                Some(f) => f,
                None => return,
            };

            // If nesting is mismatched, still record what we can.
            let phase = if frame.phase == self.phase { frame.phase } else { self.phase };
            let elapsed_ns = frame.start.elapsed().as_nanos() as u64;
            let excl_ns = elapsed_ns.saturating_sub(frame.child_ns);

            let idx = phase.idx();
            NS_TOTAL[idx].fetch_add(elapsed_ns, Ordering::Relaxed);
            NS_EXCL[idx].fetch_add(excl_ns, Ordering::Relaxed);
            NS_COUNT[idx].fetch_add(1, Ordering::Relaxed);

            if let Some(parent) = stack.last_mut() {
                parent.child_ns = parent.child_ns.saturating_add(elapsed_ns);
            }
        });
    }
}

#[inline]
pub fn scope(phase: Phase) -> ScopeGuard {
    STACK.with(|stack| {
        stack.borrow_mut().push(Frame {
            phase,
            start: Instant::now(),
            child_ns: 0,
        });
    });
    ScopeGuard { phase }
}

pub fn reset() {
    for i in 0..Phase::COUNT {
        NS_TOTAL[i].store(0, Ordering::Relaxed);
        NS_EXCL[i].store(0, Ordering::Relaxed);
        NS_COUNT[i].store(0, Ordering::Relaxed);
    }
}

pub fn report_and_reset() {
    report_and_reset_with_rays(None);
}

pub fn report_and_reset_with_rays(rays: Option<RayStatsSnapshot>) {
    // Snapshot totals then reset (so multiple renders don't mix).
    let mut any = false;
    let mut lines: Vec<String> = Vec::new();

    for p in [
        Phase::EyeTrace,
        Phase::ShadowTrace,
        Phase::ReflectionTrace,
        Phase::RefractionTrace,
        Phase::GlossyTrace,
        Phase::IStatePoolSetup,
        Phase::IStatePoolReturn,
        Phase::Shade,
        Phase::GIEngine,
        Phase::GIFinalGatherTrace,
        Phase::GIFinalGatherStateBuild,
        Phase::GIGatherCall,
        Phase::GISampleOverhead,
        Phase::GIGatherPrepare,
        Phase::GIGatherShade,
        Phase::AASample,
        Phase::AARefine,
    ] {
        let i = p.idx();
        let total = NS_TOTAL[i].swap(0, Ordering::Relaxed);
        let excl = NS_EXCL[i].swap(0, Ordering::Relaxed);
        let count = NS_COUNT[i].swap(0, Ordering::Relaxed);
        if count == 0 {
            continue;
        }
        any = true;
        let total_ms = total as f64 / 1_000_000.0;
        let excl_ms = excl as f64 / 1_000_000.0;
        let avg_us = (total as f64 / count as f64) / 1_000.0;
        let avg_excl_us = (excl as f64 / count as f64) / 1_000.0;

        let ray_count = rays.map(|r| match p {
            Phase::EyeTrace => r.eye_rays,
            Phase::ShadowTrace => r.shadow_rays,
            Phase::ReflectionTrace => r.reflection_rays,
            Phase::RefractionTrace => r.refraction_rays,
            Phase::GlossyTrace => r.glossy_rays,
            _ => 0,
        }).unwrap_or(0);

        if ray_count > 0 && matches!(p, Phase::EyeTrace | Phase::ShadowTrace | Phase::ReflectionTrace | Phase::RefractionTrace | Phase::GlossyTrace) {
            let avg_us_per_ray = (total as f64 / ray_count as f64) / 1_000.0;
            let avg_excl_us_per_ray = (excl as f64 / ray_count as f64) / 1_000.0;
            if excl != 0 && excl != total {
                lines.push(format!(
                    "  * {:<13} {:>9.2} ms excl ({} rays, avg {:>6.2} us/ray)  [incl {:>9.2} ms, avg {:>6.2} us/ray]",
                    p.name(),
                    excl_ms,
                    ray_count,
                    avg_excl_us_per_ray,
                    total_ms,
                    avg_us_per_ray
                ));
            } else {
                lines.push(format!(
                    "  * {:<13} {:>10.2} ms  ({} rays, avg {:>7.2} us/ray)",
                    p.name(),
                    total_ms,
                    ray_count,
                    avg_us_per_ray
                ));
            }
        } else {
            if excl != 0 && excl != total {
                lines.push(format!(
                    "  * {:<20} {:>9.2} ms excl ({} calls, avg {:>6.2} us)  [incl {:>9.2} ms, avg {:>6.2} us]",
                    p.name(),
                    excl_ms,
                    count,
                    avg_excl_us,
                    total_ms,
                    avg_us
                ));
            } else {
                lines.push(format!("  * {:<20} {:>10.2} ms  ({} calls, avg {:>7.2} us)", p.name(), total_ms, count, avg_us));
            }
        }
    }

    if !any {
        return;
    }

    UI::print_info(Module::SCENE, "Phase timing (coarse):".to_string());
    if let Some(r) = rays {
        if r.total_rays > 0 {
            UI::print_info(
                Module::SCENE,
                format!(
                    "  * Rays: eye={} shadow={} refl={} glossy={} refr={} total={}",
                    r.eye_rays, r.shadow_rays, r.reflection_rays, r.glossy_rays, r.refraction_rays, r.total_rays
                ),
            );
        }
    }
    for l in lines {
        UI::print_info(Module::SCENE, l);
    }
}
