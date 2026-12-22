//! Owns the timing lines `DUI_HOT_STYLE_TRACE` prints for slow elements.

use super::super::P;
use crate::syntax::File;
use dui_core::source_model as m;
use std::time::{Duration, Instant};

pub(super) fn enabled(file: &File) -> bool {
    std::env::var_os("DUI_HOT_STYLE_TRACE").is_some() && file.path.contains("features/errors")
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// Prints one line when an element's properties are done.
pub(super) struct ElementTrace {
    started: Instant,
    scoped: Duration,
}

impl ElementTrace {
    pub(super) fn start() -> Self {
        Self {
            started: Instant::now(),
            scoped: Duration::ZERO,
        }
    }

    pub(super) fn scope_resolved(&mut self) {
        self.scoped = self.started.elapsed();
        self.started = Instant::now();
    }

    pub(super) fn finish(&self, file: &File, el: &m::Element, classes: Option<&str>) {
        if !enabled(file) {
            return;
        }
        eprintln!(
            "{{\"kind\":\"style-trace\",\"file\":\"{}\",\"tag\":\"{}\",\"classes\":{:?},\"scopedMs\":{:.3},\"propertiesMs\":{:.3}}}",
            file.path,
            el.tag,
            classes,
            milliseconds(self.scoped),
            milliseconds(self.started.elapsed())
        );
    }
}

pub(super) struct PropertyCounts {
    pub(super) rules: usize,
    pub(super) candidates: usize,
    pub(super) selectors: usize,
}

pub(super) fn property(file: &File, el: &m::Element, property: P, counts: &PropertyCounts) {
    eprintln!(
        "{{\"kind\":\"property-trace\",\"file\":\"{}\",\"tag\":\"{}\",\"property\":\"{:?}\",\"ruleCount\":{},\"candidates\":{},\"selectors\":{}}}",
        file.path, el.tag, property, counts.rules, counts.candidates, counts.selectors
    );
}
