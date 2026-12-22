//! Owns the optional timing log of a map.

use serde_json::Value;
use std::time::Instant;

fn map_timing_enabled() -> bool {
    std::env::var_os("DUI_MAP_TIMING").is_some()
}

pub(super) fn log_map_timing(value: Value) {
    if map_timing_enabled() {
        eprintln!("{value}");
    }
}

pub(super) fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}
