//! Reports how long each hot edit took when `DUI_HOT_TIMING` is set.

use serde_json::Value;
use std::time::SystemTime;

fn hot_timing_enabled() -> bool {
    std::env::var_os("DUI_HOT_TIMING").is_some()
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
