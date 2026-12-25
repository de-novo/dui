//! Four by four matrices in row-vector order. Applying a then b gives a*b.
pub type Matrix = [f64; 16];

pub fn identity() -> Matrix {
    scaling(1., 1., 1.)
}

pub fn scaling(x: f64, y: f64, z: f64) -> Matrix {
    let mut matrix = [0.; 16];
    for (index, n) in [x, y, z, 1.].into_iter().enumerate() {
        matrix[index * 5] = n
    }
    matrix
}

pub fn translation(x: f64, y: f64, z: f64) -> Matrix {
    let mut matrix = identity();
    matrix[12..15].copy_from_slice(&[x, y, z]);
    matrix
}

/// Rodrigues' rotation about an axis, transposed for row vectors.
pub fn rotation(angle: f64, x: f64, y: f64, z: f64) -> Matrix {
    let length = x.hypot(y).hypot(z);
    if length == 0. {
        return identity();
    }
    let axis = [x / length, y / length, z / length];
    let (sin, cos) = angle.sin_cos();
    let mut matrix = identity();
    for row in 0..3 {
        for column in 0..3 {
            let term = if row == column {
                cos
            } else {
                let direction = if (row + 1) % 3 == column { sin } else { -sin };
                direction * axis[3 - row - column]
            };
            matrix[row * 4 + column] = (1. - cos) * axis[row] * axis[column] + term;
        }
    }
    matrix
}

pub fn concat(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|i| (0..4).map(|k| a[i / 4 * 4 + k] * b[k * 4 + i % 4]).sum())
}

/// Pivoted Gauss-Jordan elimination, with the same near-singular cutoff
/// as the native transform reader.
pub fn invert(mut matrix: Matrix) -> Option<Matrix> {
    let mut inverse = identity();
    for col in 0..4 {
        let pivot = (col..4).fold(col, |best, row| {
            if matrix[4 * row + col].abs() > matrix[4 * best + col].abs() {
                row
            } else {
                best
            }
        });
        let scale = matrix[4 * pivot + col];
        if scale.abs() < 1e-12 {
            return None;
        }
        for side in [&mut matrix, &mut inverse] {
            for k in 0..4 {
                side.swap(pivot * 4 + k, col * 4 + k);
                side[col * 4 + k] /= scale;
            }
        }
        for row in (0..4).filter(|&row| row != col) {
            let factor = matrix[row * 4 + col];
            for side in [&mut matrix, &mut inverse] {
                for k in 0..4 {
                    side[row * 4 + k] -= factor * side[col * 4 + k];
                }
            }
        }
    }
    Some(inverse)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn row_order_and_singular_matrices() {
        let t = concat(translation(2., -3., 5.), scaling(2., 4., 1.));
        assert_eq!(&t[12..15], &[4., -12., 5.]);
        let product = concat(t, invert(t).expect("invertible"));
        for (actual, expected) in product.into_iter().zip(identity()) {
            assert!((actual - expected).abs() < 1e-12);
        }
        assert!(invert(scaling(0., 1., 1.)).is_none());
        assert_eq!(rotation(1., 0., 0., 0.), identity());
    }
}
