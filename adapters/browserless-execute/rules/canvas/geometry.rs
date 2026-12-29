//! Affine matrices use [a, b, c, d, e, f], with translations in points.
//! JavaScript reads getters and coerces arguments before writing the buffer.
use super::super::VALUES;
type Matrix = [f64; 6];
fn product([a, b, c, d, e, f]: Matrix, [g, h, i, j, k, l]: Matrix) -> Matrix {
    [
        a * g + c * h,
        b * g + d * h,
        a * i + c * j,
        b * i + d * j,
        a * k + c * l + e,
        b * k + d * l + f,
    ]
}
fn inverse([a, b, c, d, e, f]: Matrix) -> Matrix {
    let det = a * d - b * c;
    if !det.is_finite() || det == 0. {
        return [f64::NAN; 6];
    }
    [
        d / det,
        -b / det,
        -c / det,
        a / det,
        (c * f - d * e) / det,
        (b * e - a * f) / det,
    ]
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_multiply() {
    VALUES.with_borrow_mut(|v| {
        let mut left = [0.; 6];
        let mut right = left;
        left.copy_from_slice(&v[..6]);
        right.copy_from_slice(&v[6..12]);
        v[..6].copy_from_slice(&product(left, right))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_inverse() {
    VALUES.with_borrow_mut(|v| {
        let mut matrix = [0.; 6];
        matrix.copy_from_slice(&v[..6]);
        v[..6].copy_from_slice(&inverse(matrix))
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_point(x: f64, y: f64, w: f64) {
    VALUES.with_borrow_mut(|v| {
        let tx = v[0] * x + v[2] * y + v[4] * w;
        let ty = v[1] * x + v[3] * y + v[5] * w;
        v[0] = tx;
        v[1] = ty;
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_and_singular_matrices() {
        let scale = [2., 0., 0., 4., 0., 0.];
        let translate = [1., 0., 0., 1., 5., 7.];
        let m = product(scale, translate);
        assert_eq!(m, [2., 0., 0., 4., 10., 28.]);
        assert_ne!(m, product(translate, scale));
        assert_eq!(product(m, inverse(m)), [1., 0., 0., 1., 0., 0.]);
        assert!(inverse([1.; 6]).iter().all(|v| v.is_nan()));
        assert!(inverse([f64::INFINITY; 6]).iter().all(|v| v.is_nan()));
    }
    #[test]
    fn directions_ignore_translation() {
        VALUES.with_borrow_mut(|v| v[..6].copy_from_slice(&[1., 2., 3., 4., 5., 6.]));
        dui_canvas_point(1., 2., 0.);
        VALUES.with_borrow(|v| assert_eq!(&v[..2], &[7., 10.]));
    }
}
