//! Markers in the middle of a path with arcs. A marker stands on every vertex of the path
//! data (SVG 2 §13.7.2), and an arc has a vertex at its ends only. The rasterizer turns an arc
//! into several curves and marks all their joints. So the markers move to an unpainted
//! sibling, where one curve with the directions of the arc's ends stands for each arc.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use svgtypes::{PathParser, PathSegment, SimplePathSegment, SimplifyingPathParser};

use super::SvgWalk;
use super::stroke_apart::own_transform;

const MARKERS: [&str; 3] = ["marker-start", "marker-mid", "marker-end"];

/// What makes the element one group with its markers.
const GROUP_EFFECTS: [&str; 4] = ["opacity", "filter", "mask", "clip-path"];

/// Whether the children of an element, or the element itself, have markers in the middle.
pub(crate) fn marked(attrs: &BTreeMap<String, String>, inherited: bool) -> bool {
    attrs
        .get("marker-mid")
        .map_or(inherited, |value| value.trim() != "none")
}

/// Moves the markers of a path with arcs to the sibling it returns.
pub(crate) fn split(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    marked: bool,
    walk: &mut SvgWalk,
) -> Option<String> {
    if tag != "path" || !marked {
        return None;
    }
    let data = one_curve_per_arc(attrs.get("d")?)?;
    let markers_first = attrs
        .get("paint-order")
        .is_some_and(|order| order.contains("markers"));
    if markers_first || GROUP_EFFECTS.iter().any(|name| attrs.contains_key(*name)) {
        walk.issues.push((
            "pathMarkerMid".into(),
            "markers on arcs with group effects or an order of their own are drawn along the arcs too"
                .into(),
        ));
        return None;
    }
    let mut out = format!(
        "<g{}><path d=\"{data}\" fill=\"none\" stroke=\"none\"",
        own_transform(attrs)
    );
    if let Some(width) = attrs.get("stroke-width") {
        let _ = write!(out, " stroke-width=\"{}\"", crate::xml_escape(width));
    }
    for name in MARKERS {
        if let Some(value) = attrs.insert(name.into(), "none".into()) {
            let _ = write!(out, " {name}=\"{}\"", crate::xml_escape(&value));
        }
    }
    out.push_str("/></g>");
    Some(out)
}

/// The path data in absolute coordinates with one curve for each arc, or `None` when it has no
/// arc or is not valid.
fn one_curve_per_arc(data: &str) -> Option<String> {
    let segments = PathParser::from(data).collect::<Result<Vec<_>, _>>().ok()?;
    if !segments
        .iter()
        .any(|segment| matches!(segment, PathSegment::EllipticalArc { .. }))
    {
        return None;
    }
    let mut pen = Pen::default();
    for segment in segments {
        pen.draw(segment)?;
    }
    Some(pen.out)
}

type Point = (f64, f64);

/// Writes path data and knows where it is.
#[derive(Default)]
struct Pen {
    out: String,
    at: Point,
    start: Point,
}

impl Pen {
    fn write(&mut self, letter: char, points: &[Point]) {
        self.out.push(letter);
        for (x, y) in points {
            let _ = write!(self.out, "{x} {y} ");
        }
        if let Some(end) = points.last() {
            self.at = *end;
        }
    }

    fn draw(&mut self, segment: PathSegment) -> Option<()> {
        use PathSegment as S;
        let (x0, y0) = self.at;
        let from = move |abs: bool, x: f64, y: f64| if abs { (x, y) } else { (x0 + x, y0 + y) };
        match segment {
            S::MoveTo { abs, x, y } => {
                self.write('M', &[from(abs, x, y)]);
                self.start = self.at;
            }
            S::LineTo { abs, x, y } => self.write('L', &[from(abs, x, y)]),
            S::HorizontalLineTo { abs, x } => self.write('L', &[(from(abs, x, 0.).0, y0)]),
            S::VerticalLineTo { abs, y } => self.write('L', &[(x0, from(abs, 0., y).1)]),
            S::CurveTo {
                abs,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => self.write(
                'C',
                &[from(abs, x1, y1), from(abs, x2, y2), from(abs, x, y)],
            ),
            S::SmoothCurveTo { abs, x2, y2, x, y } => {
                self.write('S', &[from(abs, x2, y2), from(abs, x, y)]);
            }
            S::Quadratic { abs, x1, y1, x, y } => {
                self.write('Q', &[from(abs, x1, y1), from(abs, x, y)]);
            }
            S::SmoothQuadratic { abs, x, y } => self.write('T', &[from(abs, x, y)]),
            S::EllipticalArc {
                abs,
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                let end = from(abs, x, y);
                let (large, sweep) = (u8::from(large_arc), u8::from(sweep));
                let arc = format!(
                    "M{x0} {y0}A{rx} {ry} {x_axis_rotation} {large} {sweep} {} {}",
                    end.0, end.1
                );
                match ends(&arc)? {
                    Some((first, last)) => self.write('C', &[first, last, end]),
                    None => self.write('L', &[end]),
                }
            }
            S::ClosePath { .. } => {
                self.write('Z', &[]);
                self.at = self.start;
            }
        }
        Some(())
    }
}

/// The first and the last control point of the curves of one arc; `Some(None)` when the arc is
/// a straight line.
fn ends(arc: &str) -> Option<Option<(Point, Point)>> {
    let mut found: Option<(Point, Point)> = None;
    for segment in SimplifyingPathParser::from(arc) {
        if let SimplePathSegment::CurveTo { x1, y1, x2, y2, .. } = segment.ok()? {
            let first = found.map_or((x1, y1), |(first, _)| first);
            found = Some((first, (x2, y2)));
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_becomes_one_curve_with_its_end_directions() {
        assert_eq!(one_curve_per_arc("M0 0L10 10"), None);
        // A half circle from (10,20) over the top to (30,20) leaves up and arrives down.
        let path = one_curve_per_arc("M10 20a10 10 0 0 1 20 0h5").expect("an arc");
        let numbers: Vec<f64> = path
            .split(|c: char| c.is_ascii_alphabetic() || c == ' ')
            .filter_map(|word| word.parse().ok())
            .collect();
        assert_eq!(path.matches('C').count(), 1);
        let [_, _, x1, y1, x2, y2, x, y, lx, ly] = numbers[..] else {
            panic!("{path}");
        };
        assert!((x1 - 10.).abs() < 1e-6 && y1 < 20., "{path}");
        assert!((x2 - 30.).abs() < 1e-6 && y2 < 20., "{path}");
        assert_eq!((x, y, lx, ly), (30., 20., 35., 20.));
    }

    #[test]
    fn the_markers_move_to_the_sibling() {
        let mut attrs = BTreeMap::from(
            [("d", "M0 0A5 5 0 0 1 10 0"), ("marker-mid", "url(#m)")]
                .map(|(name, value)| (name.to_owned(), value.to_owned())),
        );
        let sibling = split("path", &mut attrs, true, &mut SvgWalk::default()).expect("sibling");
        assert_eq!(attrs["marker-mid"], "none");
        assert!(sibling.contains("marker-mid=\"url(#m)\"") && !sibling.contains("marker-end"));
    }
}
