//! Projective transforms: Compose's 4x4 `Matrix` with a perspective part and SwiftUI's
//! `ProjectionTransform`. The model's transform is affine, so what is drawn under such a
//! matrix is a layer seen through it. Recorded matrices are in column-major order. A
//! drawing is flat, at z = 0, so the z row and column of a 4x4 matrix never show.
use super::read::items;
use super::space::{Matrix, Step, Steps, in_space, invert};
use crate::FactValue as V;

/// The 3x3 matrix in rows of a column-major matrix of 6, 9 or 16 values.
pub fn flat(v: &V) -> Option<[f64; 9]> {
    let m = items(v)?
        .iter()
        .map(|n| n.number().filter(|n| n.is_finite()))
        .collect::<Option<Vec<_>>>()?;
    let of = |at: [usize; 9]| at.map(|i| m[i]);
    match m.len() {
        6 => Some([m[0], m[2], m[4], m[1], m[3], m[5], 0., 0., 1.]),
        9 => Some(of([0, 3, 6, 1, 4, 7, 2, 5, 8])),
        16 => Some(of([0, 4, 12, 1, 5, 13, 3, 7, 15])),
        _ => None,
    }
}
/// The affine form of a matrix that divides by a constant.
pub fn affine(m: [f64; 9]) -> Option<Matrix> {
    (m[6] == 0. && m[7] == 0. && m[8] != 0.)
        .then(|| [m[0], m[3], m[1], m[4], m[2], m[5]].map(|n| n / m[8]))
}
fn rows([a, b, c, d, e, f]: Matrix) -> [f64; 9] {
    [a, c, e, b, d, f, 0., 0., 1.]
}
fn product(a: [f64; 9], b: [f64; 9]) -> [f64; 9] {
    std::array::from_fn(|at| (0..3).map(|k| a[at / 3 * 3 + k] * b[k * 3 + at % 3]).sum())
}

/// Every layer's projection in the drawing's space. Under a transform without an inverse
/// nothing is drawn, whatever the projection.
pub fn place_projections(steps: Steps) -> Steps {
    in_space(steps, |mut step, matrix| {
        if let Step::Layer(layer) = &mut step {
            layer.projection = layer
                .projection
                .zip(invert(matrix))
                .map(|(m, back)| product(product(rows(matrix), m), rows(back)));
        }
        vec![step]
    })
}
