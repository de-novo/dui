//! Reject partial measurements. The entry contains the same measured
//! box for all three size views, at the ratio of this frame.
pub const FIELDS: &[&str] = &[
    "contentWidth",
    "contentHeight",
    "paddingLeft",
    "paddingTop",
    "borderWidth",
    "borderHeight",
];

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_known(w: f64, h: f64, x: f64, y: f64, bw: f64, bh: f64) -> bool {
    [w, h, x, y, bw, bh].into_iter().all(f64::is_finite)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resize_device(value: f64, ratio: f64) -> f64 {
    let size = if ratio == 0. || ratio.is_nan() {
        value
    } else {
        value * ratio
    };
    // ECMAScript rounds half-way cases towards +infinity and preserves -0.
    let lower = size.floor();
    if size - lower < 0.5 {
        lower
    } else {
        size.ceil()
    }
}
