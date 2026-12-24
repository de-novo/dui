//! Owns the timing log of extraction phases.

use std::{
    cell::RefCell,
    fs,
    io::Write,
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub(crate) fn timing_enabled() -> bool {
    std::env::var_os("DUI_HOT_TIMING").is_some()
}

fn timing_wall_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

thread_local! {
    static PHASE_LOG: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Append extract phase lines to `path` for one measurement. `None` stops recording.
#[doc(hidden)]
pub fn set_extract_phase_log(path: Option<PathBuf>) {
    PHASE_LOG.with(|slot| *slot.borrow_mut() = path);
}

pub(crate) fn log_extract_phase(phase: &str, start: Instant) {
    record_phase(phase, start, true);
}

pub(crate) fn record_phase(phase: &str, start: Instant, emit: bool) {
    let line = format!(
        "{{\"kind\":\"extract-phase\",\"phase\":\"{}\",\"ms\":{:.3},\"wallMs\":{}}}",
        phase,
        start.elapsed().as_secs_f64() * 1000.0,
        timing_wall_ms()
    );
    if emit && timing_enabled() {
        eprintln!("{line}");
    }
    PHASE_LOG.with(|slot| {
        let Some(path) = slot.borrow().clone() else {
            return;
        };
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{line}");
        }
    });
}

pub(crate) fn log_render_file(path: &str, cached: bool, start: Instant) {
    if timing_enabled() {
        eprintln!(
            "{{\"kind\":\"render-file\",\"path\":\"{}\",\"cached\":{},\"ms\":{:.3},\"wallMs\":{}}}",
            path,
            cached,
            start.elapsed().as_secs_f64() * 1000.0,
            timing_wall_ms()
        );
    }
}
