//! Blending two matrices through their parts (CSS Transforms 1 §11.1, CSS Transforms 2 §10).

/// A 4×4 matrix as columns, as `matrix3d()` writes it.
pub(super) type Matrix = [[f64; 4]; 4];

pub(super) const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

pub(super) type Quaternion = [f64; 4];

pub(super) fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.0; 4]; 4];
    for (column, target) in out.iter_mut().enumerate() {
        for (row, cell) in target.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[k][row] * b[column][k]).sum();
        }
    }
    out
}

/// Whether the matrix moves points only inside the plane of the page.
pub(super) fn is_flat(m: &Matrix) -> bool {
    m[0][2] == 0.0
        && m[0][3] == 0.0
        && m[1][2] == 0.0
        && m[1][3] == 0.0
        && m[2] == IDENTITY[2]
        && m[3][2] == 0.0
        && m[3][3] == 1.0
}

/// A flat matrix as translate · rotate · skew · scale, the order in which CSS Transforms 2
/// §10 takes a matrix apart. The algorithm for flat matrices in CSS Transforms 1 §11.1 gives
/// other values on the way when a matrix is sheared; browsers use this one.
#[derive(Clone, Copy)]
struct Flat {
    translate: [f64; 2],
    scale: [f64; 2],
    skew: f64,
    turn: f64,
}

fn split_flat(m: &Matrix) -> Option<Flat> {
    let (a, b, c, d) = (m[0][0], m[0][1], m[1][0], m[1][1]);
    let determinant = a * d - b * c;
    let width = a.hypot(b);
    if determinant == 0.0 || width == 0.0 {
        return None;
    }
    let mut flat = Flat {
        translate: [m[3][0], m[3][1]],
        scale: [width, determinant.abs() / width],
        skew: (a * c + b * d) / determinant.abs(),
        turn: b.atan2(a),
    };
    // A mirrored matrix flips the axis with the smaller entry.
    if determinant < 0.0 {
        flat.skew = -flat.skew;
        if a < d {
            flat.scale[0] = -flat.scale[0];
            flat.turn = (-b).atan2(-a);
        } else {
            flat.scale[1] = -flat.scale[1];
        }
    }
    Some(flat)
}

fn join_flat(flat: &Flat) -> Matrix {
    let (sin, cos) = flat.turn.sin_cos();
    let mut out = IDENTITY;
    [out[0][0], out[0][1]] = [cos, sin].map(|v| v * flat.scale[0]);
    out[1][0] = (cos * flat.skew - sin) * flat.scale[1];
    out[1][1] = (sin * flat.skew + cos) * flat.scale[1];
    [out[3][0], out[3][1]] = flat.translate;
    out
}

/// The matrices turn the shorter way.
fn blend_flat(from: &Matrix, to: &Matrix, p: f64) -> Option<Matrix> {
    let (a, b) = (split_flat(from)?, split_flat(to)?);
    let mut way = b.turn - a.turn;
    if way.abs() > std::f64::consts::PI {
        way -= std::f64::consts::TAU.copysign(way);
    }
    Some(join_flat(&Flat {
        translate: mix(a.translate, b.translate, p),
        scale: mix(a.scale, b.scale, p),
        skew: a.skew + (b.skew - a.skew) * p,
        turn: a.turn + way * p,
    }))
}

fn mix<const N: usize>(a: [f64; N], b: [f64; N], p: f64) -> [f64; N] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * p)
}

struct Space {
    translate: [f64; 3],
    scale: [f64; 3],
    /// Shears of xy, xz and yz.
    skew: [f64; 3],
    perspective: [f64; 4],
    turn: Quaternion,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `a + scale · b`.
fn along(a: [f64; 3], b: [f64; 3], scale: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + b[i] * scale)
}

fn unit(v: [f64; 3]) -> (f64, [f64; 3]) {
    let length = dot(v, v).sqrt();
    (length, v.map(|x| x / length))
}

/// Solves `transpose(linear) · x = row` for the perspective part.
fn perspective(m: &Matrix) -> Option<[f64; 4]> {
    let row = [m[0][3], m[1][3], m[2][3], m[3][3]];
    if row[..3] == [0.0; 3] {
        return Some([0.0, 0.0, 0.0, 1.0]);
    }
    // The equations: for each column, the point that column names gives its bottom entry.
    let mut system: [[f64; 5]; 4] = std::array::from_fn(|column| {
        let affine = [m[column][0], m[column][1], m[column][2]];
        let last = if column == 3 { 1.0 } else { 0.0 };
        [affine[0], affine[1], affine[2], last, row[column]]
    });
    for pivot in 0..4 {
        let best = (pivot..4)
            .max_by(|a, b| system[*a][pivot].abs().total_cmp(&system[*b][pivot].abs()))?;
        system.swap(pivot, best);
        let lead = system[pivot][pivot];
        if lead.abs() < 1e-12 {
            return None;
        }
        let row = system[pivot].map(|v| v / lead);
        system[pivot] = row;
        for (index, other) in system.iter_mut().enumerate() {
            if index != pivot {
                let factor = other[pivot];
                for (cell, value) in other.iter_mut().zip(row) {
                    *cell -= factor * value;
                }
            }
        }
    }
    Some([system[0][4], system[1][4], system[2][4], system[3][4]])
}

fn split_space(m: &Matrix) -> Option<Space> {
    if m[3][3] == 0.0 {
        return None;
    }
    let m: Matrix = m.map(|column| column.map(|v| v / m[3][3]));
    let perspective = perspective(&m)?;
    let translate = [m[3][0], m[3][1], m[3][2]];
    let mut axis: [[f64; 3]; 3] = std::array::from_fn(|i| [m[i][0], m[i][1], m[i][2]]);
    if dot(axis[0], cross(axis[1], axis[2])) == 0.0 {
        return None;
    }
    let mut scale = [0.0; 3];
    let mut skew = [0.0; 3];
    (scale[0], axis[0]) = unit(axis[0]);
    skew[0] = dot(axis[0], axis[1]);
    axis[1] = along(axis[1], axis[0], -skew[0]);
    (scale[1], axis[1]) = unit(axis[1]);
    skew[0] /= scale[1];
    skew[1] = dot(axis[0], axis[2]);
    axis[2] = along(axis[2], axis[0], -skew[1]);
    skew[2] = dot(axis[1], axis[2]);
    axis[2] = along(axis[2], axis[1], -skew[2]);
    (scale[2], axis[2]) = unit(axis[2]);
    skew[1] /= scale[2];
    skew[2] /= scale[2];
    if dot(axis[0], cross(axis[1], axis[2])) < 0.0 {
        scale = scale.map(|v| -v);
        axis = axis.map(|v| v.map(|x| -x));
    }
    Some(Space {
        translate,
        scale,
        skew,
        perspective,
        turn: quaternion(&axis),
    })
}

/// The turn whose matrix has the given columns.
fn quaternion(axis: &[[f64; 3]; 3]) -> Quaternion {
    let [x, y, z] = *axis;
    let part = |value: f64| 0.5 * value.max(0.0).sqrt();
    let signed = |size: f64, sign: f64| if sign < 0.0 { -size } else { size };
    [
        signed(part(1.0 + x[0] - y[1] - z[2]), y[2] - z[1]),
        signed(part(1.0 - x[0] + y[1] - z[2]), z[0] - x[2]),
        signed(part(1.0 - x[0] - y[1] + z[2]), x[1] - y[0]),
        part(1.0 + x[0] + y[1] + z[2]),
    ]
}

/// Spherical blending over the shorter way.
pub(super) fn slerp(a: Quaternion, b: Quaternion, p: f64) -> Quaternion {
    let mut product: f64 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    let mut b = b;
    if product < 0.0 {
        product = -product;
        b = b.map(|v| -v);
    }
    let angle = product.clamp(-1.0, 1.0).acos();
    if angle.sin().abs() < 1e-9 {
        return a;
    }
    let (keep, take) = (
        ((1.0 - p) * angle).sin() / angle.sin(),
        (p * angle).sin() / angle.sin(),
    );
    std::array::from_fn(|i| a[i] * keep + b[i] * take)
}

pub(super) fn turned([x, y, z, w]: Quaternion) -> Matrix {
    let mut out = IDENTITY;
    out[0] = [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y + z * w),
        2.0 * (x * z - y * w),
        0.0,
    ];
    out[1] = [
        2.0 * (x * y - z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + x * w),
        0.0,
    ];
    out[2] = [
        2.0 * (x * z + y * w),
        2.0 * (y * z - x * w),
        1.0 - 2.0 * (x * x + y * y),
        0.0,
    ];
    out
}

fn join_space(space: &Space) -> Matrix {
    let mut out = IDENTITY;
    for (column, value) in out.iter_mut().zip(space.perspective) {
        column[3] = value;
    }
    let mut moved = IDENTITY;
    [moved[3][0], moved[3][1], moved[3][2]] = space.translate;
    out = multiply(&multiply(&out, &moved), &turned(space.turn));
    let [xy, xz, yz] = space.skew;
    for (column, row, amount) in [(2, 1, yz), (2, 0, xz), (1, 0, xy)] {
        let mut shear = IDENTITY;
        shear[column][row] = amount;
        out = multiply(&out, &shear);
    }
    let mut scaled = IDENTITY;
    for (index, scale) in space.scale.into_iter().enumerate() {
        scaled[index][index] = scale;
    }
    multiply(&out, &scaled)
}

/// `None` when one of the matrices flattens the box to nothing and has no parts.
pub(super) fn blend(from: &Matrix, to: &Matrix, p: f64) -> Option<Matrix> {
    if is_flat(from) && is_flat(to) {
        return blend_flat(from, to, p);
    }
    let (a, b) = (split_space(from)?, split_space(to)?);
    Some(join_space(&Space {
        translate: mix(a.translate, b.translate, p),
        scale: mix(a.scale, b.scale, p),
        skew: mix(a.skew, b.skew, p),
        perspective: mix(a.perspective, b.perspective, p),
        turn: slerp(a.turn, b.turn, p),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> Matrix {
        let mut out = IDENTITY;
        [out[0][0], out[0][1]] = [a, b];
        [out[1][0], out[1][1]] = [c, d];
        [out[3][0], out[3][1]] = [e, f];
        out
    }

    fn close(actual: &Matrix, expected: &Matrix) {
        for (a, b) in actual.iter().flatten().zip(expected.iter().flatten()) {
            assert!((a - b).abs() < 1e-9, "{actual:?}\n{expected:?}");
        }
    }

    #[test]
    fn the_ends_come_back_unchanged() {
        let sheared = flat(1.0, 0.5, -0.3, 2.0, 10.0, -4.0);
        let mirrored = flat(-1.0, 0.2, 0.1, 1.5, 0.0, 0.0);
        close(&blend(&sheared, &mirrored, 0.0).expect("parts"), &sheared);
        close(&blend(&sheared, &mirrored, 1.0).expect("parts"), &mirrored);
        let mut tilted = multiply(
            &turned([0.0, 0.5_f64.sqrt(), 0.0, 0.5_f64.sqrt()]),
            &sheared,
        );
        tilted[2][3] = -0.002;
        close(&blend(&tilted, &IDENTITY, 0.0).expect("parts"), &tilted);
        close(&blend(&tilted, &sheared, 1.0).expect("parts"), &sheared);
    }

    /// The values that Chrome gives half way.
    #[test]
    fn sheared_and_mirrored_matrices_blend_as_in_a_browser() {
        let half = |from: Matrix, to: Matrix| blend(&from, &to, 0.5).expect("parts");
        let near = |actual: &Matrix, expected: &Matrix| {
            for (a, b) in actual.iter().flatten().zip(expected.iter().flatten()) {
                assert!((a - b).abs() < 1e-3, "{actual:?}\n{expected:?}");
            }
        };
        near(
            &half(
                flat(1.0, 0.0, 0.577_350_269, 1.0, 0.0, 0.0),
                flat(0.0, 1.0, -1.5, 0.0, 20.0, 10.0),
            ),
            &flat(0.707, 0.707, -0.629, 1.139, 10.0, 5.0),
        );
        near(
            &half(
                flat(1.0, 0.3, 0.2, -2.0, 5.0, 5.0),
                flat(0.5, 1.0, -1.0, 0.2, 10.0, 0.0),
            ),
            &flat(0.827, 0.696, 0.333, -0.366, 7.5, 2.5),
        );
        near(
            &half(
                flat(-1.0, 0.0, 0.0, -1.0, 0.0, 0.0),
                flat(1.0, 0.2, 0.0, 1.0, 0.0, 0.0),
            ),
            &flat(-0.1, 1.005, -0.995, 0.001, 0.0, 0.0),
        );
    }

    #[test]
    fn half_of_a_quarter_turn_is_an_eighth() {
        let quarter = flat(0.0, 1.0, -1.0, 0.0, 0.0, 0.0);
        let h = 0.5_f64.sqrt();
        close(
            &blend(&IDENTITY, &quarter, 0.5).expect("parts"),
            &flat(h, h, -h, h, 0.0, 0.0),
        );
        assert!(blend(&flat(0.0, 0.0, 0.0, 0.0, 0.0, 0.0), &quarter, 0.5).is_none());
    }
}
