//! Owns the optional timing log of a map.

use serde_json::Value;

fn map_timing_enabled() -> bool {
    std::env::var_os("DUI_MAP_TIMING").is_some()
}

pub(super) fn log_map_timing(value: Value) {
    if map_timing_enabled() {
        eprintln!("{value}");
    }
}
