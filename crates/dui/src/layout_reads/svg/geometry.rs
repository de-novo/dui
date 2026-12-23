//! Rectangles, viewports and 2D matrices of SVG user space.

use crate::layout_reads::rects::VisualMatrix;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SvgRect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

impl SvgRect {
    pub(super) fn empty() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        }
    }

    pub(super) fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        }
    }

    pub(super) fn finite(self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|value| value.is_finite())
    }
}

/// The proven nearest SVG viewport coordinate-system dimensions, used to resolve SVG
/// percentage lengths (SVG 2 §8.3) and default `width`/`height` (`100%`) on nested `<svg>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SvgViewport {
    pub(super) width: f64,
    pub(super) height: f64,
}

impl SvgViewport {
    pub(super) fn normalized_diagonal(self) -> f64 {
        ((self.width * self.width + self.height * self.height) / 2.0).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SvgMatrix {
    pub(super) a: f64,
    pub(super) b: f64,
    pub(super) c: f64,
    pub(super) d: f64,
    pub(super) e: f64,
    pub(super) f: f64,
}

impl From<VisualMatrix> for SvgMatrix {
    fn from(value: VisualMatrix) -> Self {
        Self {
            a: value.a,
            b: value.b,
            c: value.c,
            d: value.d,
            e: value.e,
            f: value.f,
        }
    }
}

impl SvgMatrix {
    pub(super) fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    pub(super) fn translate(x: f64, y: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: x,
            f: y,
        }
    }

    pub(super) fn scale(sx: f64, sy: f64) -> Self {
        Self {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            e: 0.0,
            f: 0.0,
        }
    }

    pub(super) fn multiply(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.c * rhs.b,
            b: self.b * rhs.a + self.d * rhs.b,
            c: self.a * rhs.c + self.c * rhs.d,
            d: self.b * rhs.c + self.d * rhs.d,
            e: self.a * rhs.e + self.c * rhs.f + self.e,
            f: self.b * rhs.e + self.d * rhs.f + self.f,
        }
    }

    pub(super) fn is_translation_only(self) -> bool {
        (self.a - 1.0).abs() <= 1e-12
            && self.b.abs() <= 1e-12
            && self.c.abs() <= 1e-12
            && (self.d - 1.0).abs() <= 1e-12
    }

    fn point(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// Transform the four corners of an object bounding box through this 2D affine matrix
    /// and return their axis-aligned bounding box (SVG 2 §15.5, CSSOM View §7).
    pub(super) fn transform_rect(self, rect: SvgRect) -> Result<SvgRect, String> {
        if !self.finite() || !rect.finite() {
            return Err("SVG bounding box is not finite".to_owned());
        }
        let points = [
            self.point(rect.x, rect.y),
            self.point(rect.x + rect.width, rect.y),
            self.point(rect.x, rect.y + rect.height),
            self.point(rect.x + rect.width, rect.y + rect.height),
        ];
        if points
            .iter()
            .any(|(px, py)| !px.is_finite() || !py.is_finite())
        {
            return Err("transformed SVG bounding box is not finite".to_owned());
        }
        let min_x = points
            .iter()
            .map(|point| point.0)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let max_x = points
            .iter()
            .map(|point| point.0)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let min_y = points
            .iter()
            .map(|point| point.1)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let max_y = points
            .iter()
            .map(|point| point.1)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let out = SvgRect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        };
        if !out.finite() {
            return Err("transformed SVG bounding box is not finite".to_owned());
        }
        Ok(out)
    }

    pub(super) fn finite(self) -> bool {
        [self.a, self.b, self.c, self.d, self.e, self.f]
            .iter()
            .all(|value| value.is_finite())
    }
}
