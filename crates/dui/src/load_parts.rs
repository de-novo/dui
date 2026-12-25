//! Measurement only, not for main: where the time of one load goes, by parts of this thread.
use std::{cell::RefCell, collections::BTreeMap, io::Write as _, time::Instant};
thread_local! { static SPENT: RefCell<BTreeMap<&'static str, (u32, f64)>> = const { RefCell::new(BTreeMap::new()) }; }
pub(crate) fn note(part: &'static str, since: Instant) {
    SPENT.with_borrow_mut(|spent| {
        let one = spent.entry(part).or_default();
        one.0 += 1;
        one.1 += since.elapsed().as_secs_f64() * 1000.0;
    });
}
pub(crate) fn time<T>(part: &'static str, work: impl FnOnce() -> T) -> T {
    let since = Instant::now();
    let done = work();
    note(part, since);
    done
}
pub(crate) fn begin() {
    SPENT.with_borrow_mut(BTreeMap::clear);
}
pub(crate) fn end(screen: &str, begun: f64, times: &serde_json::Value) {
    let Some(file) = std::env::var_os("DUI_LOAD_PARTS") else {
        return;
    };
    let line = SPENT.with_borrow(|spent| serde_json::json!({"screen": screen, "begun": begun, "parts": spent, "times": times}));
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let _ = writeln!(file, "{line}");
    }
}
