//! Study only: how long each part of reading and laying out a saved screen works, without rests.
use std::cell::{Cell, RefCell};
use web_time::Instant;
thread_local! {
    static BEGAN: Cell<Option<Instant>> = const { Cell::new(None) };
    static WORK: Cell<f64> = const { Cell::new(0.0) };
    static LAST: Cell<f64> = const { Cell::new(0.0) };
    static ALL: RefCell<Vec<(&'static str, f64)>> = const { RefCell::new(Vec::new()) };
}
fn now() -> f64 {
    WORK.get()
        + BEGAN
            .get()
            .map_or(0.0, |at| at.elapsed().as_secs_f64() * 1000.0)
}
pub fn work<T>(run: impl FnOnce() -> T) -> T {
    BEGAN.set(Some(Instant::now()));
    let out = run();
    WORK.set(now());
    BEGAN.set(None);
    out
}
pub fn begin() {
    LAST.set(now());
    ALL.with_borrow_mut(Vec::clear);
}
pub fn mark(name: &'static str) {
    let at = now();
    ALL.with_borrow_mut(|all| all.push((name, at - LAST.get())));
    LAST.set(at);
}
pub fn say(what: &str) {
    let line = ALL.with_borrow(|all| {
        let parts: Vec<_> = all.iter().map(|(n, ms)| format!("{n} {ms:.1}")).collect();
        format!("STAGES {what}: {}", parts.join(", "))
    });
    #[cfg(target_family = "wasm")]
    web_sys::console::log_1(&line.into());
    #[cfg(not(target_family = "wasm"))]
    eprintln!("{line}");
}
