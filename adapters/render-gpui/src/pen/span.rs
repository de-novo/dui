//! TEMPORARY timers.
use std::{cell::RefCell, collections::BTreeMap, time::Instant};
thread_local! { static SPANS: RefCell<BTreeMap<&'static str, (usize, f64)>> = RefCell::default(); }
pub(crate) struct Span(&'static str, Instant);
pub(crate) fn span(name: &'static str) -> Span {
    Span(name, Instant::now())
}
impl Drop for Span {
    fn drop(&mut self) {
        let ms = self.1.elapsed().as_secs_f64() * 1e3;
        SPANS.with(|s| {
            let mut s = s.borrow_mut();
            let e = s.entry(self.0).or_default();
            e.0 += 1;
            e.1 += ms;
        });
    }
}
pub(crate) fn report() -> String {
    SPANS
        .with(|s| std::mem::take(&mut *s.borrow_mut()))
        .iter()
        .map(|(k, (n, ms))| format!("{k} {n}x {ms:.1}"))
        .collect::<Vec<_>>()
        .join("; ")
}
