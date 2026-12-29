//! CSS-independent SVG transform attributes on descendants of the queried
//! node. Transform all four corners before folding the child into its parent.
use super::{Rect, space};
use std::f64::consts::PI;

#[derive(Clone, Copy)]
struct Matrix([f64; 6]);

impl Matrix {
    fn translate(x: f64, y: f64) -> Self {
        Self([1., 0., 0., 1., x, y])
    }
    fn then(self, right: Self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let [g, h, i, j, k, l] = right.0;
        Self([
            a * g + c * h,
            b * g + d * h,
            a * i + c * j,
            b * i + d * j,
            a * k + c * l + e,
            b * k + d * l + f,
        ])
    }

    fn parse(name: &str, values: &[f64]) -> Option<Self> {
        match (name, values) {
            ("matrix", [a, b, c, d, e, f]) => Some(Self([*a, *b, *c, *d, *e, *f])),
            ("translate", [x]) => Some(Self::translate(*x, 0.)),
            ("translate", [x, y]) => Some(Self::translate(*x, *y)),
            ("scale", [s]) => Some(Self([*s, 0., 0., *s, 0., 0.])),
            ("scale", [x, y]) => Some(Self([*x, 0., 0., *y, 0., 0.])),
            ("rotate", [angle] | [angle, _, _]) => {
                let (sin, cos) = (angle * PI / 180.).sin_cos();
                let turn = Self([cos, sin, -sin, cos, 0., 0.]);
                Some(if let [_, x, y] = values {
                    Self::translate(*x, *y)
                        .then(turn)
                        .then(Self::translate(-x, -y))
                } else {
                    turn
                })
            }
            _ => None,
        }
    }

    fn point(self, x: f64, y: f64) -> Option<Rect> {
        let [a, b, c, d, e, f] = self.0;
        let point = Rect::point(a * x + c * y + e, b * x + d * y + f);
        point.valid()
    }

    fn apply(self, Rect([x, y, w, h]): Rect) -> Option<Rect> {
        let mut result = self.point(x, y)?;
        for (x, y) in [(x + w, y), (x, y + h), (x + w, y + h)] {
            result = result.union(self.point(x, y)?);
        }
        result.valid()
    }
}

fn separator(ch: char) -> bool {
    space(ch) || ch == ','
}

pub(super) fn transform(text: &str, rect: Rect) -> Option<Rect> {
    let mut matrix = Matrix::translate(0., 0.);
    let mut rest = text.trim_start_matches(separator);
    while !rest.is_empty() {
        let (name, tail) = rest.split_once('(')?;
        let (fields, after) = tail.split_once(')')?;
        let mut args = [0.; 6];
        let mut length = 0;
        for value in fields.split(separator).filter(|value| !value.is_empty()) {
            let number = value.parse::<f64>().ok()?;
            if !number.is_finite() {
                return None;
            }
            *args.get_mut(length)? = number;
            length += 1;
        }
        let next = Matrix::parse(name.trim_end_matches(space), &args[..length])?;
        matrix = matrix.then(next);
        rest = after.trim_start_matches(separator);
    }
    matrix.apply(rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composition_and_reflection_use_all_four_corners() {
        let r = Rect([1., 2., 3., 4.]);
        assert_eq!(
            transform("translate(10 20) scale(2,3)", r),
            Some(Rect([12., 26., 6., 12.]))
        );
        assert_eq!(
            transform("matrix(-1,0,0,1,4,8)", r),
            Some(Rect([0., 10., 3., 4.]))
        );
        let rotated = transform("rotate(90,1,2)", r).expect("turn");
        for (v, want) in rotated.0.iter().zip([-3., 2., 4., 3.]) {
            assert!((v - want).abs() < 1e-10);
        }
        assert!(transform("translate(1e500 2)", r).is_none());
        assert!(transform("scale(1) invalid(2)", r).is_none());
    }
}
