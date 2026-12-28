//! Recover a row's projective transform from its four recorded screen corners.
use super::*;

pub(super) type Point = [f64; 2];
pub(super) type Corners = [Point; 4];
pub(super) struct Projection([f64; 8]);

impl Projection {
    pub(super) fn fit(left: f64, width: f64, height: f64, corners: Corners) -> Read<Self> {
        let mut rows = [[0.; 9]; 8];
        let src = [
            [left, 0.],
            [left + width, 0.],
            [left + width, height],
            [left, height],
        ];
        for (i, ([x, y], [u, v])) in src.into_iter().zip(corners).enumerate() {
            rows[2 * i] = [x, y, 1., 0., 0., 0., -u * x, -u * y, u];
            rows[2 * i + 1] = [0., 0., 0., x, y, 1., -v * x, -v * y, v];
        }
        for i in 0..8 {
            let mut best = i;
            for k in i + 1..8 {
                if rows[k][i].abs() > rows[best][i].abs() {
                    best = k
                }
            }
            rows.swap(i, best);
            let pivot = rows[i];
            if pivot[i].abs() < 1e-12 {
                return Err("the corners of a row lie on one line".to_owned());
            }
            for (k, row) in rows.iter_mut().enumerate() {
                if i == k {
                    continue;
                }
                let factor = row[i] / pivot[i];
                for (v, base) in row.iter_mut().zip(pivot) {
                    *v -= factor * base
                }
            }
        }
        Ok(Self(std::array::from_fn(|i| rows[i][8] / rows[i][i])))
    }

    pub(super) fn apply(&self, [x, y]: Point) -> Point {
        let [a, c, e, b, d, f, g, h] = self.0;
        let z = g * x + h * y + 1.;
        [(a * x + c * y + e) / z, (b * x + d * y + f) / z]
    }

    pub(super) fn matrix(&self) -> F {
        let [a, c, e, b, d, f, g, h] = self.0;
        let matrix = [a, b, 0., g, c, d, 0., h, 0., 0., 1., 0., e, f, 0., 1.];
        let precise = matrix.map(|v| number(format!("{v:.6e}").parse().unwrap_or(v)));
        F::object([
            ("kind", text("transforms")),
            (
                "operations",
                list([F::object([("matrix3d", list(precise))])]),
            ),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_each_corner_to_the_recorded_point() {
        let corners = [[45., 18.6], [166., 18.6], [166.2, 23.1], [41.3, 23.1]];
        let p = Projection::fit(33.65, 133., 32., corners).expect("row");
        for (src, [x, y]) in [[33.65, 0.], [166.65, 0.], [166.65, 32.], [33.65, 32.]]
            .into_iter()
            .zip(corners)
        {
            let [u, v] = p.apply(src);
            assert!((u - x).hypot(v - y) < 1e-9);
        }
    }
    #[test]
    fn rejects_a_singular_projection() {
        assert!(
            matches!(Projection::fit(0.,10.,10.,[[0.,5.];4]),Err(e) if e=="the corners of a row lie on one line")
        )
    }
}
