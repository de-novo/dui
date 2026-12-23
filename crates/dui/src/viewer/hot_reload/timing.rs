//! Reports how long each hot edit took when `DUI_HOT_TIMING` is set.

use serde_json::Value;
use std::time::{Instant, SystemTime};

fn hot_timing_enabled() -> bool {
    std::env::var_os("DUI_HOT_TIMING").is_some()
}

/// One timed step, with the wall clock at its start.
pub(super) struct Stopwatch {
    pub(super) wall_ms: u128,
    started: Instant,
}

impl Stopwatch {
    pub(super) fn start() -> Self {
        let started = Instant::now();
        Self {
            wall_ms: hot_wall_ms(),
            started,
        }
    }

    pub(super) fn elapsed_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }
}

pub(super) fn hot_wall_ms() -> u128 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

pub(super) fn log_hot_timing(value: Value) {
    if hot_timing_enabled() {
        eprintln!("{value}");
    }
}
