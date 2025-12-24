use std::fmt;
use std::time::{Duration, Instant};

/// Simple wall-clock timer used for build diagnostics.
#[derive(Clone, Debug)]
pub struct Timer {
    start: Option<Instant>,
    elapsed: Duration,
}

impl Timer {
    pub fn new() -> Self {
        Self { start: None, elapsed: Duration::ZERO }
    }

    pub fn start(&mut self) {
        self.start = Some(Instant::now());
    }

    pub fn end(&mut self) {
        if let Some(s) = self.start.take() {
            self.elapsed += s.elapsed();
        }
    }

    pub fn elapsed(&self) -> Duration {
        if let Some(s) = self.start {
            return self.elapsed + s.elapsed();
        }
        self.elapsed
    }
}

impl Default for Timer {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for Timer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total_secs = self.elapsed().as_secs_f64();
        let hours = (total_secs / 3600.0).floor() as i32;
        let minutes = ((total_secs / 60.0) % 60.0).floor() as i32;
        let seconds = total_secs % 60.0;
        write!(f, "{}:{:02}:{:04.1}", hours, minutes, seconds)
    }
}
