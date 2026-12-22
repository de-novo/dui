//! The points that bound the segments of a path: their ends and exact extrema.

use super::geometry::SvgRect;
use std::f64::consts::PI;

const TURN: f64 = 2.0 * PI;

type Point = (f64, f64);

/// Points whose bounding box is that of the path.
#[derive(Default)]
pub(super) struct PathExtrema(Vec<Point>);

/// An elliptical arc as path data writes it.
#[derive(Clone, Copy)]
pub(super) struct EndpointArc {
    pub(super) from: Point,
    pub(super) radii: (f64, f64),
    pub(super) rotation: f64,
    pub(super) large_arc: bool,
    pub(super) sweep: bool,
    pub(super) to: Point,
}

/// An elliptical arc around its center.
struct CenterArc {
    center: Point,
    radii: (f64, f64),
    /// The sine and cosine of the rotation of the ellipse.
    rotation: (f64, f64),
    start: f64,
    delta: f64,
}

impl PathExtrema {
    fn push(&mut self, (x, y): Point) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("SVG path coordinates are not finite".to_owned());
        }
        self.0.push((x, y));
        Ok(())
    }

    pub(super) fn line(&mut self, from: Point, to: Point) -> Result<(), String> {
        self.push(from)?;
        self.push(to)
    }

    pub(super) fn cubic(&mut self, [p0, p1, p2, p3]: [Point; 4]) -> Result<(), String> {
        self.line(p0, p3)?;
        let along_x = cubic_parameters(p0.0, p1.0, p2.0, p3.0);
        let along_y = cubic_parameters(p0.1, p1.1, p2.1, p3.1);
        for t in along_x.into_iter().chain(along_y) {
            self.push((
                cubic_at(p0.0, p1.0, p2.0, p3.0, t),
                cubic_at(p0.1, p1.1, p2.1, p3.1, t),
            ))?;
        }
        Ok(())
    }

    pub(super) fn quadratic(&mut self, [p0, p1, p2]: [Point; 3]) -> Result<(), String> {
        self.line(p0, p2)?;
        for (a, b, c) in [(p0.0, p1.0, p2.0), (p0.1, p1.1, p2.1)] {
            let denominator = a - 2.0 * b + c;
            if denominator.abs() <= 1e-12 {
                continue;
            }
            let t = (a - b) / denominator;
            if t > 0.0 && t < 1.0 {
                self.push((quad_at(p0.0, p1.0, p2.0, t), quad_at(p0.1, p1.1, p2.1, t)))?;
            }
        }
        Ok(())
    }

    /// The exact extrema of an elliptical arc (SVG 1.1 §F.6, SVG 2 §9.5.1). The center form
    /// makes the x/y extrema the rotated ellipse's axis angles; only extrema inside the
    /// signed sweep contribute to the object bbox.
    pub(super) fn arc(&mut self, arc: EndpointArc) -> Result<(), String> {
        if arc.radii.0 < 0.0 || arc.radii.1 < 0.0 {
            return Err("SVG elliptical arc has a negative radius".to_owned());
        }
        self.line(arc.from, arc.to)?;
        let Some(arc) = CenterArc::of(arc) else {
            return Ok(());
        };
        let ((rx, ry), (sin, cos)) = (arc.radii, arc.rotation);
        for theta in [
            (-ry * sin).atan2(rx * cos),
            (-ry * sin).atan2(rx * cos) + PI,
            (ry * cos).atan2(rx * sin),
            (ry * cos).atan2(rx * sin) + PI,
        ] {
            if arc.covers(theta) {
                self.push(arc.point(theta))?;
            }
        }
        Ok(())
    }

    /// The box around the points; none without points.
    pub(super) fn bounds(&self) -> Result<Option<SvgRect>, String> {
        if self.0.is_empty() {
            return Ok(None);
        }
        let bound = |axis: fn(&Point) -> f64, pick: fn(f64, f64) -> f64| {
            self.0.iter().map(axis).reduce(pick).unwrap_or(0.0)
        };
        let (min_x, max_x) = (bound(|p| p.0, f64::min), bound(|p| p.0, f64::max));
        let (min_y, max_y) = (bound(|p| p.1, f64::min), bound(|p| p.1, f64::max));
        let out = SvgRect {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        };
        if !out.finite() {
            return Err("SVG path bounding box is not finite".to_owned());
        }
        Ok(Some(out))
    }
}

impl CenterArc {
    /// The center form of an arc; none for one that is a line or nothing.
    fn of(arc: EndpointArc) -> Option<Self> {
        let ((x0, y0), (x1, y1)) = (arc.from, arc.to);
        if (x0 - x1).abs() <= f64::EPSILON && (y0 - y1).abs() <= f64::EPSILON {
            return None;
        }
        let (mut rx, mut ry) = arc.radii;
        if rx == 0.0 || ry == 0.0 {
            return None;
        }
        let (sin_phi, cos_phi) = arc.rotation.to_radians().sin_cos();
        let dx = (x0 - x1) / 2.0;
        let dy = (y0 - y1) / 2.0;
        let x1_prime = cos_phi * dx + sin_phi * dy;
        let y1_prime = -sin_phi * dx + cos_phi * dy;
        let lambda = x1_prime * x1_prime / (rx * rx) + y1_prime * y1_prime / (ry * ry);
        if lambda > 1.0 {
            let scale = lambda.sqrt();
            rx *= scale;
            ry *= scale;
        }
        let (rx2, ry2) = (rx * rx, ry * ry);
        let (x1p2, y1p2) = (x1_prime * x1_prime, y1_prime * y1_prime);
        let denominator = rx2 * y1p2 + ry2 * x1p2;
        if denominator <= 0.0 {
            return None;
        }
        let numerator = rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2;
        let side = if arc.large_arc == arc.sweep {
            -1.0
        } else {
            1.0
        };
        let center_scale = side * (numerator / denominator).max(0.0).sqrt();
        let cx_prime = center_scale * rx * y1_prime / ry;
        let cy_prime = -center_scale * ry * x1_prime / rx;
        let start = ((y1_prime - cy_prime) / ry).atan2((x1_prime - cx_prime) / rx);
        let end = ((-y1_prime - cy_prime) / ry).atan2((-x1_prime - cx_prime) / rx);
        let mut delta = end - start;
        if arc.sweep && delta < 0.0 {
            delta += TURN;
        } else if !arc.sweep && delta > 0.0 {
            delta -= TURN;
        }
        Some(Self {
            center: (
                cos_phi * cx_prime - sin_phi * cy_prime + (x0 + x1) / 2.0,
                sin_phi * cx_prime + cos_phi * cy_prime + (y0 + y1) / 2.0,
            ),
            radii: (rx, ry),
            rotation: (sin_phi, cos_phi),
            start,
            delta,
        })
    }

    fn point(&self, theta: f64) -> Point {
        let ((cx, cy), (rx, ry), (sin_phi, cos_phi)) = (self.center, self.radii, self.rotation);
        (
            cx + rx * cos_phi * theta.cos() - ry * sin_phi * theta.sin(),
            cy + rx * sin_phi * theta.cos() + ry * cos_phi * theta.sin(),
        )
    }

    /// Whether the arc passes the angle `theta`.
    fn covers(&self, theta: f64) -> bool {
        if self.delta >= 0.0 {
            (theta - self.start).rem_euclid(TURN) <= self.delta + 1e-12
        } else {
            (self.start - theta).rem_euclid(TURN) <= -self.delta + 1e-12
        }
    }
}

fn cubic_at(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let mt = 1.0 - t;
    mt * mt * mt * p0 + 3.0 * mt * mt * t * p1 + 3.0 * mt * t * t * p2 + t * t * t * p3
}

fn quad_at(p0: f64, p1: f64, p2: f64, t: f64) -> f64 {
    let mt = 1.0 - t;
    mt * mt * p0 + 2.0 * mt * t * p1 + t * t * p2
}

/// Where a cubic curve turns along one axis.
fn cubic_parameters(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    let a = 3.0 * (-p0 + 3.0 * p1 - 3.0 * p2 + p3);
    let b = 6.0 * (p0 - 2.0 * p1 + p2);
    let c = 3.0 * (p1 - p0);
    let mut roots = Vec::new();
    if a.abs() < 1e-12 {
        if b.abs() > 1e-12 {
            roots.push(-c / b);
        }
    } else {
        let discriminant = b * b - 4.0 * a * c;
        if discriminant >= 0.0 {
            let root = discriminant.sqrt();
            roots.push((-b + root) / (2.0 * a));
            roots.push((-b - root) / (2.0 * a));
        }
    }
    roots.into_iter().filter(|t| *t > 0.0 && *t < 1.0).collect()
}
