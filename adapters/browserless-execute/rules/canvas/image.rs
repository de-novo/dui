//! Preserve overload and error order. In the typed-array overload width
//! and byte length must pass before the host may coerce an explicit height.
use super::super::VALUES;

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_width(width: f64) -> bool {
    width.is_finite() && width > 0.
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_pixels(bytes: f64) -> bool {
    bytes % 4. == 0.
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_whole_rows(width: f64, bytes: f64) -> bool {
    (bytes / 4.) % width == 0.
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_rows(width: f64, bytes: f64) -> f64 {
    bytes / 4. / width
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_height(height: f64, expected: f64) -> bool {
    height.is_finite() && height > 0. && height == expected
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_image(width: f64, height: f64) -> usize {
    if !width.is_finite() || !height.is_finite() || width <= 0. || height <= 0. {
        return 1;
    }
    if width * height > 16. * 1024. * 1024. {
        return 2;
    }
    0
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_gradient(count: usize) -> usize {
    VALUES.with_borrow(|v| {
        if !matches!(count, 3 | 4 | 6) || !v[..count].iter().all(|n| n.is_finite()) {
            return 1;
        }
        if count == 6 && (v[2] < 0. || v[5] < 0.) {
            return 2;
        }
        0
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_metrics(width: f64, size: f64) {
    VALUES.with_borrow_mut(|v| {
        if width.is_finite() && size.is_finite() {
            v[..6].copy_from_slice(&[width, 0., size * 0.8, size * 0.2, size * 0.64, -size * 0.2]);
        } else {
            v[..6].fill(f64::NAN)
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_failures_before_allocation() {
        assert!(!dui_canvas_width(0.));
        assert!(!dui_canvas_whole_rows(2., 12.));
        assert!(!dui_canvas_pixels(7.));
        assert!(!dui_canvas_height(1., 2.));
        assert_eq!(dui_canvas_rows(2., 16.), 2.);
        assert_eq!(dui_canvas_image(f64::INFINITY, 1.), 1);
        assert_eq!(dui_canvas_image(4096., 4096.), 0);
        assert_eq!(dui_canvas_image(4097., 4096.), 2);
    }
    #[test]
    fn invalid_coordinate_precedes_negative_radius() {
        VALUES.with_borrow_mut(|v| {
            v[2] = -1.;
            v[5] = f64::NAN;
        });
        assert_eq!(dui_canvas_gradient(6), 1);
        VALUES.with_borrow_mut(|v| v[5] = 0.);
        assert_eq!(dui_canvas_gradient(6), 2);
        assert_eq!(dui_canvas_gradient(4), 0);
    }
}
