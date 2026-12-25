use super::{Argument, Node};
use dui_core::source_model::DrawSegment as Segment;
use std::f64::consts::{PI, TAU};

#[derive(Default)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Default)]
pub struct Pen {
    pub x: f64,
    pub y: f64,
    start: Point,
    cubic: Option<[f64; 2]>,
    quad: Option<[f64; 2]>,
}

impl Node {
    fn number(&self, name: &str) -> Option<f64> {
        match self.args.get(name)? {
            Argument::Number(n) => Some(*n),
            Argument::Flag(_) => None,
        }
    }

    fn flag(&self, name: &str) -> Option<bool> {
        match self.args.get(name)? {
            Argument::Flag(b) => Some(*b),
            Argument::Number(n) if *n == 0. || *n == 1. => Some(*n == 1.),
            Argument::Number(_) => None,
        }
    }
}

impl Pen {
    pub(in crate::drawing) fn clear_controls(&mut self) {
        self.quad = None;
        self.cubic = None;
    }

    pub(super) fn append(&mut self, node: &Node, out: &mut Vec<Segment>) -> Result<(), String> {
        let segment = self
            .step(node)
            .ok_or_else(|| format!("the path node {} is not path data", node.op))?;
        out.extend(segment);
        Ok(())
    }

    /// No change to the pen until the complete command has been read.
    fn step(&mut self, n: &Node) -> Option<Option<Segment>> {
        let relative = n.op.strip_prefix("relative");
        let mut relative_name;
        let op = if let Some(rest) = relative {
            relative_name = rest.to_owned();
            relative_name.get_mut(..1)?.make_ascii_lowercase();
            relative_name.as_str()
        } else {
            n.op.as_str()
        };
        let (dx, dy) = if relative.is_some() {
            (self.x, self.y)
        } else {
            (0., 0.)
        };
        let reflect = |last: Option<[f64; 2]>| {
            last.map_or([self.x, self.y], |[a, b]| {
                [2. * self.x - a, 2. * self.y - b]
            })
        };
        let mut cubic = None;
        let mut quad = None;
        let (x, y) = match op {
            "close" => (self.start.x, self.start.y),
            "horizontalTo" => (dx + n.number("x")?, self.y),
            "verticalTo" => (self.x, dy + n.number("y")?),
            _ => (dx + n.number("x")?, dy + n.number("y")?),
        };
        let segment = match op {
            "moveTo" => {
                self.start = Point { x, y };
                Some(Segment::Move { x, y })
            }
            "lineTo" | "horizontalTo" | "verticalTo" => Some(Segment::Line { x, y }),
            "curveTo" | "cubicTo" | "reflectiveCurveTo" => {
                let [x1, y1] = if op == "reflectiveCurveTo" {
                    reflect(self.cubic)
                } else {
                    [dx + n.number("x1")?, dy + n.number("y1")?]
                };
                let (x2, y2) = (dx + n.number("x2")?, dy + n.number("y2")?);
                cubic = Some([x2, y2]);
                Some(Segment::Cubic {
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                })
            }
            "quadTo" | "quadraticTo" | "quadraticBezierTo" | "reflectiveQuadTo" => {
                let [x1, y1] = if op == "reflectiveQuadTo" {
                    reflect(self.quad)
                } else {
                    [dx + n.number("x1")?, dy + n.number("y1")?]
                };
                quad = Some([x1, y1]);
                Some(Segment::Quad { x1, y1, x, y })
            }
            "arcTo" => arc(n, [self.x, self.y], [x, y])?,
            "close" => Some(Segment::Close),
            _ => return None,
        };
        (self.x, self.y, self.cubic, self.quad) = (x, y, cubic, quad);
        Some(segment)
    }
}

/// SVG 2 implementation notes B.2.4–5. Transform the chord midpoint
/// into the ellipse frame, correct small radii, and solve for the centre.
fn arc(n: &Node, [x0, y0]: [f64; 2], [x, y]: [f64; 2]) -> Option<Option<Segment>> {
    let mut rx = n.number("rx")?.abs();
    let mut ry = n.number("ry")?.abs();
    let rotation = n.number("rotation")? % 360. * PI / 180.;
    let sweep = n.flag("sweep")?;
    let large = n.flag("largeArc")?;
    if (x, y) == (x0, y0) {
        return Some(None);
    }
    if rx == 0. || ry == 0. {
        return Some(Some(Segment::Line { x, y }));
    }
    let (sin, cos) = rotation.sin_cos();
    let (hx, hy) = ((x0 - x) / 2., (y0 - y) / 2.);
    let (a, b) = (cos * hx + sin * hy, cos * hy - sin * hx);
    let scale = a * a / (rx * rx) + b * b / (ry * ry);
    if scale > 1. {
        rx *= scale.sqrt();
        ry *= scale.sqrt()
    }
    let (p, q) = (rx * rx * b * b, ry * ry * a * a);
    let factor = ((rx * rx * ry * ry - p - q) / (p + q)).max(0.).sqrt()
        * if large == sweep { -1. } else { 1. };
    let (u, v) = (factor * rx * b / ry, -factor * ry * a / rx);
    let cx = cos * u - sin * v + (x0 + x) / 2.;
    let cy = sin * u + cos * v + (y0 + y) / 2.;
    let angle = |xx: f64, yy: f64| ((yy - v) / ry).atan2((xx - u) / rx);
    let start = angle(a, b);
    let mut delta = angle(-a, -b) - start;
    if sweep && delta < 0. {
        delta += TAU
    }
    if !sweep && delta > 0. {
        delta -= TAU
    }
    Some(Some(Segment::Arc {
        cx,
        cy,
        rx,
        ry,
        rotation,
        start,
        end: start + delta,
        counterclockwise: !sweep,
    }))
}
