//! Vector images: a tree of groups and paths in a viewport, drawn into a rectangle. The
//! Compose `ImageVector` and Android `VectorDrawable` share it: each group moves its children
//! by translate(translation + pivot) · rotate(rotation) · scale(scale) · translate(-pivot)
//! and may clip them to its path; each path is filled, then stroked, with its own alpha.
use super::paint::{filled, painted};
use super::read::*;
use super::shape;
use super::space::*;
use crate::FactValue as V;
use crate::drawing::{geometry, shapes::radians};
use dui_core::source_model::{DrawBlend, DrawFillRule as Rule, DrawSegment as S};

const MAX_DEPTH: usize = 64;

/// A turn and a scale about a pivot, then a move.
pub fn placement(angle: f64, [sx, sy]: [f64; 2], [px, py]: [f64; 2], [x, y]: [f64; 2]) -> Matrix {
    let (sin, cos) = radians(angle, true).sin_cos();
    let [a, b, c, d] = [cos * sx, sin * sx, -sin * sy, cos * sy];
    [
        a,
        b,
        c,
        d,
        x + px - (a * px + c * py),
        y + py - (b * px + d * py),
    ]
}

pub fn drawn(v: &V, degrees: bool) -> Read<Steps> {
    let viewport = part(v, "viewport");
    let [w, h] = [number(viewport, "width"), number(viewport, "height")];
    if !flag(v, "rect") || w.is_nan() || h.is_nan() || w <= 0. || h <= 0. {
        return unmodeled("the viewport or rectangle was not recorded");
    }
    let [left, top, width, height] = place(edges(part(v, "rect")));
    let tint = part(v, "tint");
    let tinted = tint.field("color");
    // A tint is a color filter on the image; `source-in` keeps the image's shape. Other
    // filter modes blend the tint with each pixel, which a fill does not express.
    let mode = text_or(tint, "blend", "source-in");
    if tinted.is_some() && mode != "source-in" {
        return unmodeled(format!("the tint mode {mode} is not modeled"));
    }
    let mut body = group(part(v, "root"), degrees, 0)?;
    if let Some(color) = tinted {
        let paint = record([("color", color.clone()), ("blend", word("source-in"))]);
        body.extend(filled(sized(w, h).outline(None), &paint)?)
    }
    let alpha = number_or(v, "alpha", 1.);
    if tinted.is_some() || alpha != 1. {
        body = layered(Layer::new(alpha, DrawBlend::SourceOver), body)
    }
    let mut steps = vec![moved(left, top)];
    if flag(v, "mirrored") {
        steps.push(transform([-1., 0., 0., 1., width, 0.]))
    }
    steps.push(transform([width / w, 0., 0., height / h, 0., 0.]));
    steps.extend(body);
    Ok(scope(steps))
}

fn group(g: &V, degrees: bool, depth: usize) -> Read<Steps> {
    let refuse = |reason| Ok(vec![unsupported("vectorImage", reason)]);
    if depth > MAX_DEPTH {
        return refuse("the group tree is too deep".to_owned());
    }
    let matrix = placement(
        number_or(g, "rotation", 0.),
        pair_or(g, "scale", 1.),
        pair_or(g, "pivot", 0.),
        pair_or(g, "translation", 0.),
    );
    let mut own = vec![];
    if matrix != IDENTITY {
        own.push(transform(matrix))
    }
    if flag(g, "clip") {
        match shape::path(part(g, "clip"), degrees) {
            Err(Halt::Unmodeled(reason)) => return refuse(reason),
            path => {
                let (segments, rule) = path?;
                own.push(clip(segments, rule))
            }
        }
    }
    let mut children = vec![];
    for child in list(g, "children").unwrap_or_default() {
        children.extend(if flag(child, "group") {
            group(part(child, "group"), degrees, depth + 1)?
        } else if flag(child, "path") {
            reported("vectorImage", path(part(child, "path"), degrees))?
        } else {
            vec![]
        })
    }
    if own.is_empty() {
        return Ok(children);
    }
    own.extend(children);
    Ok(scope(own))
}

/// The stroked segments of a trimmed path. Android documents `trimPathStart` and
/// `trimPathEnd` as the fractions of the path kept and `trimPathOffset` as a shift of that
/// region, which continues at the start when it runs past the end. A trim is kept on one
/// contour, the case every reading of the trim agrees on, and on the stroke.
fn trimmed(p: &V, segments: &[S]) -> Read<Option<Vec<S>>> {
    let [start, end, offset] = [
        number_or(p, "trimStart", 0.),
        number_or(p, "trimEnd", 1.),
        number_or(p, "trimOffset", 0.),
    ];
    if [start, end, offset] == [0., 1., 0.] {
        return Ok(None);
    }
    if flag(p, "fill") {
        return unmodeled("a filled trimmed vector path is not modeled");
    }
    if geometry::contours(segments) > 1 {
        return unmodeled("a trimmed vector path of more than one contour is not modeled");
    }
    if !(start >= 0. && end <= 1. && start <= end) {
        return unmodeled("a vector path trim outside 0 to 1 is not modeled");
    }
    if !offset.is_finite() {
        return invalid("the offset of a trim was not recorded");
    }
    let shift = offset - offset.floor();
    let (from, to) = (start + shift, end + shift);
    let cut = |from, to| geometry::trim(segments, from, to);
    Ok(Some(if to <= 1. {
        cut(from, to)
    } else if from >= 1. {
        cut(from - 1., to - 1.)
    } else {
        [cut(from, 1.), cut(0., to - 1.)].concat()
    }))
}

fn path(p: &V, degrees: bool) -> Read<Steps> {
    let (segments, rule) = shape::path(part(p, "path"), degrees)?;
    let stroked = trimmed(p, &segments)?;
    // Both platforms default a path's stroke width to 0, a hairline of one device pixel.
    let width = number(p, "strokeWidth");
    if flag(p, "stroke") && (width.is_nan() || width <= 0.) {
        return unmodeled("a hairline stroke (width 0) is not modeled");
    }
    let own = |key, alpha, style| {
        let paint = part(p, key);
        let alpha = number_or(paint, "alpha", 1.) * number_or(p, alpha, 1.);
        with(paint, [("alpha", num(alpha)), ("style", word(style))])
    };
    let mut out = vec![];
    if flag(p, "fill") {
        let paint = own("fill", "fillAlpha", "fill");
        out.extend(painted(segments.clone(), &paint, rule, false)?)
    }
    if flag(p, "stroke") {
        let paint = own("stroke", "strokeAlpha", "stroke");
        let or = |key, default| given(p, key).cloned().unwrap_or(default);
        let paint = with(
            &paint,
            [
                ("strokeWidth", num(width)),
                ("cap", or("cap", word("butt"))),
                ("join", or("join", word("miter"))),
                ("miter", or("miter", num(4.))),
            ],
        );
        let line = stroked.unwrap_or(segments);
        out.extend(painted(line, &paint, Rule::Nonzero, false)?)
    }
    Ok(out)
}
