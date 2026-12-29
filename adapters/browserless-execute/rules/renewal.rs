// Each update keeps modules alive until the worker is replaced. Measure
// growth against the room left after opening, so a large initial document
// alone cannot cause a loop of replacements. A negative delay keeps the
// worker, zero renews immediately, and a positive one waits for quiet.
#[unsafe(no_mangle)]
pub extern "C" fn dui_renew_after_ms(opened: f64, last: f64, cap: f64) -> i32 {
    let room = cap - opened;
    if room <= 0. {
        return -1;
    }
    let used = (last - opened) / room;
    if used < 0.5 {
        -1
    } else if used >= 0.75 {
        0
    } else {
        2000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_size_is_excluded_and_a_full_baseline_never_loops() {
        assert_eq!(dui_renew_after_ms(900., 900., 1000.), -1);
        assert_eq!(dui_renew_after_ms(900., 850., 1000.), -1);
        assert_eq!(dui_renew_after_ms(900., 949., 1000.), -1);
        assert_eq!(dui_renew_after_ms(900., 950., 1000.), 2000);
        assert_eq!(dui_renew_after_ms(900., 974., 1000.), 2000);
        assert_eq!(dui_renew_after_ms(900., 975., 1000.), 0);
        assert_eq!(dui_renew_after_ms(1000., 1000., 1000.), -1);
    }
}
