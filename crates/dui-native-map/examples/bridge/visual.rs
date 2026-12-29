//! Timeline geometry for moving text, clipped progress and partial transitions.
//! Transfer only numbers. The caller holds the source nodes and style handles.
use std::cell::Cell;
thread_local! {
    static MARQUEE: Cell<[f64;4]> = const { Cell::new([0.;4]) };
}

// The SDK rounds a negative tie towards positive infinity.
fn nearest(x: f64) -> f64 {
    let low = x.floor();
    if x - low >= 0.5 {
        (low + 1.).copysign(x)
    } else {
        low
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn marquee_clock(
    content: f64,
    space: f64,
    speed: f64,
    pause: f64,
    first: f64,
    whole: bool,
    rtl: bool,
    before: bool,
) -> *const f64 {
    let way = content + if whole { nearest(space) } else { space };
    let run = way / (speed.abs() / 1000.);
    let run = if whole { run.ceil() } else { run };
    let duration = pause + run;
    let end = if (speed < 0.) == rtl { -way } else { way };
    let turn = if before { pause } else { run } / duration;
    let delay = if before { first - pause } else { 0. };
    MARQUEE.with(|out| {
        out.set([
            duration,
            end,
            if turn > 0. && turn < 1. { turn } else { 0. },
            delay,
        ]);
        out.as_ptr().cast()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn transition_offset(start: f64, end: f64, at: f64) -> f64 {
    (at - start) / (end - start)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_spacing_and_rtl_share_the_same_clock() {
        marquee_clock(100., -1.5, 100., 10., 0., true, true, true);
        assert_eq!(MARQUEE.get(), [1000., 99., 0.01, -10.]);
        marquee_clock(100., 0., -100., 0., 0., false, true, false);
        assert_eq!(MARQUEE.get(), [1000., -100., 0., 0.]);
        assert_eq!(nearest(-0.5).to_bits(), (-0_f64).to_bits());
    }
    #[test]
    fn clipping_and_partial_intervals() {
        assert_eq!(transition_offset(0.25, 0.75, 0.5), 0.5);
        assert!(transition_offset(1., 1., 1.).is_nan());
    }
}
