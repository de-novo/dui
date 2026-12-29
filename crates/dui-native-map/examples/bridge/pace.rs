//! Numeric components in original host order. Return one offset per frame in
//! the same allocation after consuming the coordinates needed by each pair.
use std::cell::RefCell;
thread_local! {
    static POINTS: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn pace_reserve(length: usize) -> *mut f64 {
    POINTS.with_borrow_mut(|values| {
        if values
            .try_reserve(length.saturating_sub(values.len()))
            .is_err()
        {
            return std::ptr::null_mut();
        }
        values.resize(length, 0.);
        values.as_mut_ptr()
    })
}

// Normalization avoids overflow and compensated addition preserves small axes.
fn distance(a: &[f64], b: &[f64]) -> f64 {
    let changes = || a.iter().zip(b).map(|(x, y)| (x - y).abs());
    let largest = changes().fold(0., f64::max);
    if largest == 0. || !largest.is_finite() {
        return largest;
    }
    let (mut sum, mut error) = (0., 0.);
    for delta in changes() {
        let scaled = delta / largest;
        let term = scaled * scaled - error;
        let next = sum + term;
        error = (next - sum) - term;
        sum = next;
    }
    sum.sqrt() * largest
}
fn offsets(v: &mut [f64], width: usize) -> bool {
    if width == 0 || !v.len().is_multiple_of(width) {
        return false;
    }
    let count = v.len() / width;
    let mut way = 0.;
    for i in 1..count {
        let start = i * width;
        way += distance(&v[start - width..start], &v[start..start + width]);
        v[i - 1] = way;
    }
    if way == 0. || way.is_nan() {
        return false;
    }
    for i in (1..count).rev() {
        v[i] = v[i - 1] / way;
    }
    v[0] = 0.;
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn pace_offsets(width: usize) -> bool {
    POINTS.with_borrow_mut(|v| offsets(v, width))
}

/// Replace lengths by their normalized prefix sums. The allocation belongs
/// to the host call, just as for paced keyframes.
#[unsafe(no_mangle)]
pub extern "C" fn picture_offsets() -> f64 {
    POINTS.with_borrow_mut(|values| {
        let total = values.iter().fold(0., |sum, &duration| sum + duration);
        let mut start = 0.;
        for duration in values {
            let next = start + *duration;
            *duration = start / total;
            start = next;
        }
        total
    })
}

/// Area, center and moment about the center in vertex order. The existing
/// coordinate allocation receives the four aggregate values after reading.
#[unsafe(no_mangle)]
pub extern "C" fn body_outline(count: usize) -> bool {
    POINTS.with_borrow_mut(|all| {
        if count > all.len() / 2 || all.len() < 4 {
            return false;
        }
        let points = &all[..count * 2];
        let (mut area, mut x, mut y, mut turning) = (0., 0., 0., 0.);
        for i in 0..count {
            let j = (i + 1) % count;
            let (a, b, c, d) = (
                points[2 * i],
                points[2 * i + 1],
                points[2 * j],
                points[2 * j + 1],
            );
            let cross = a * d - c * b;
            area += cross;
            x += (a + c) * cross;
            y += (b + d) * cross;
            turning += cross * (a * a + a * c + c * c + b * b + b * d + d * d);
        }
        area /= 2.;
        x /= 6. * area;
        y /= 6. * area;
        all[..4].copy_from_slice(&[area.abs(), x, y, turning / 12. / area - x * x - y * y]);
        true
    })
}

#[cfg(test)]
#[test]
fn center_and_area_do_not_depend_on_winding() {
    for corners in [
        vec![0., 0., 4., 0., 4., 2., 0., 2.],
        vec![0., 2., 4., 2., 4., 0., 0., 0.],
    ] {
        POINTS.set(corners);
        assert!(body_outline(4));
        POINTS.with_borrow(|v| {
            assert_eq!(&v[..3], &[8., 2., 1.]);
            assert!((v[3] - 5. / 3.).abs() < 1e-12);
        });
        assert!(!body_outline(5));
    }
}
#[cfg(test)]
#[test]
fn picture_starts_keep_zero_length_images() {
    POINTS.set(vec![0., 1., 2., 1.]);
    assert_eq!(picture_offsets(), 4.);
    POINTS.with_borrow(|v| assert_eq!(v, &[0., 0., 0.25, 0.75]));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proportional_time_preserves_stationary_frames_and_extreme_distances() {
        for scale in [1e-200, 1., 1e200] {
            let mut rows = [
                0.,
                0.,
                3. * scale,
                4. * scale,
                3. * scale,
                4. * scale,
                6. * scale,
                8. * scale,
            ];
            assert!(offsets(&mut rows, 2));
            assert_eq!(rows[..4], [0., 0.5, 0.5, 1.]);
        }
        assert!(!offsets(&mut [5., 5.], 1));
        assert!(!offsets(&mut [0., f64::NAN, 4.], 1));
        let mut line = [0., 1., 4.];
        assert!(offsets(&mut line, 1));
        assert_eq!(line, [0., 0.25, 1.]);
    }
}
