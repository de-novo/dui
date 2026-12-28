//! Independent window proof arithmetic. Return the six coefficients together,
//! preserving IEEE values through the synchronous Wasm binding.
use std::cell::Cell;
thread_local! {
    static AFFINE: Cell<[f64;6]> = const { Cell::new([0.;6]) };
}

#[unsafe(no_mangle)]
pub extern "C" fn window_time(time: f64, delay: f64, duration: f64) -> f64 {
    let elapsed = time - delay;
    if elapsed.is_nan() || duration.is_nan() {
        return f64::NAN;
    }
    elapsed.max(0.).min(duration)
}

#[unsafe(no_mangle)]
pub extern "C" fn window_edge(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

// The first, second and fourth corners determine the affine map. Translate
// back from the centred coordinates and apply it after the earlier children.
#[unsafe(no_mangle)]
pub extern "C" fn window_map(
    width: f64,
    height: f64,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    x3: f64,
    y3: f64,
    p: f64,
    q: f64,
    r: f64,
    s: f64,
    t: f64,
    u: f64,
) -> *const f64 {
    let (a, b, c, d) = (
        (x1 - x0) / width,
        (y1 - y0) / width,
        (x3 - x0) / height,
        (y3 - y0) / height,
    );
    let (e, f) = (x0 + width / 2., y0 + height / 2.);
    AFFINE.with(|out| {
        out.set([
            a * p + c * q,
            b * p + d * q,
            a * r + c * s,
            b * r + d * s,
            a * t + c * u + e,
            b * t + d * u + f,
        ]);
        out.as_ptr().cast()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_scale_after_translation_scales_the_offset() {
        window_map(
            10., 20., -5., -10., 15., -10., -5., 50., 1., 0., 0., 1., 4., 5.,
        );
        assert_eq!(AFFINE.get(), [2., 0., 0., 3., 8., 15.]);
        assert_eq!(window_time(10., 15., 20.), 0.);
        assert_eq!(window_time(40., 15., 20.), 20.);
        assert!(window_time(f64::NAN, 15., 20.).is_nan());
        assert_eq!(window_edge(-4., 0., 0.75), -1.);
    }
}
