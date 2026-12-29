//! Apple paths in resolved, element-local coordinates. A CGPath supplies
//! concrete elements. A constructor supplies a rectangle, never source text.
use super::{FactValue as F, KindContext, length, option, outlines, read, shapes::Rect};
use crate::{FactUnit, Unit};
use dui_core::source_model::{
    self as sm, DrawSegment, LengthUnit::Dp, PathSegment, StyleValue as Style,
};
use serde::Deserialize;
use std::f64::consts::TAU;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scalar {
    value: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Points<T> {
    value: T,
    unit: FactUnit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dash {
    pattern: Points<Vec<f64>>,
    count: Scalar,
    phase: Points<f64>,
}

// setLineDash(_:count:phase:) reads a prefix of the buffer. Check the
// complete call for either write so a bad pattern cannot leave a phase.
pub(super) fn dash(v: Option<&F>, c: &KindContext<'_>) -> Option<Style> {
    let Dash {
        pattern,
        count,
        phase,
    } = read(v.filter(|item| item.is_object())?)?;
    let count = count.value;
    if *c.unit != FactUnit::None
        || pattern.unit != FactUnit::Known(Unit::Dp)
        || phase.unit != FactUnit::Known(Unit::Dp)
        || count.fract() != 0.
        || count < 0.
        || count > pattern.value.len() as f64
    {
        return None;
    }
    let prefix = &pattern.value[..count as usize];
    if prefix.iter().any(|&n| n < 0.) || (!prefix.is_empty() && prefix.iter().all(|&n| n == 0.)) {
        return None;
    }
    match c.rule.property.as_deref()? {
        "strokeDashArray" if prefix.is_empty() => Some(Style::Keyword {
            value: "none".into(),
        }),
        "strokeDashArray" => Some(Style::DashPattern {
            dashes: prefix.iter().map(|&n| length(n, Dp)).collect(),
        }),
        "strokeDashOffset" => Some(Style::Length {
            value: phase.value,
            unit: Dp,
        }),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Interval {
    from: Scalar,
    to: Scalar,
}

pub(super) fn trim(v: Option<&F>, c: &KindContext<'_>) -> Option<Style> {
    let Interval { from, to } = read(v.filter(|item| item.is_object())?)?;
    // Path.trimmedPath has two required arguments, unlike Shape.trim.
    if *c.unit != FactUnit::None || !(0. <= from.value && from.value <= to.value && to.value <= 1.)
    {
        return None;
    }
    let value = match c.rule.property.as_deref()? {
        "pathTrimStart" => from.value,
        "pathTrimEnd" => to.value,
        _ => return None,
    };
    Some(Style::Number { value })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn local(c: &KindContext<'_>) -> bool {
    *c.unit == FactUnit::None && option(c, "yAxis") == Some("down")
}

pub(super) fn rectangle(v: Option<&F>, c: &KindContext<'_>) -> Option<Style> {
    let Bounds {
        x,
        y,
        width,
        height,
    } = read(v.filter(|item| item.is_object())?)?;
    let rect = Rect {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    };
    if !local(c)
        || rect.right <= x
        || rect.bottom <= y
        || !rect.right.is_finite()
        || !rect.bottom.is_finite()
    {
        return None;
    }
    let parts = match option(c, "geometry")? {
        "rectangle" => rect.outline(None),
        // UIKit and SwiftUI start on the right and close the contour.
        // NSBezierPath(ovalIn:) has a different start and no close.
        "ellipse" => vec![rect.arc(0., TAU), DrawSegment::Close],
        _ => return None,
    };
    let segments =
        serde_json::from_value(serde_json::Value::Array(outlines::shape_segments(&parts))).ok()?;
    Some(path(segments))
}

fn path(segments: Vec<PathSegment>) -> Style {
    Style::ClipShape {
        clips: vec![sm::ClipShapeClip {
            shape: sm::ClipShape::Path(sm::ClipShapePath {
                path: sm::ClipShapePathShape {
                    segments,
                    fill_rule: None,
                },
            }),
            reference_box: None,
        }],
    }
}

// CGPath.apply exposes only absolute moves, lines, quadratics, cubics
// and closes. Do not interpret a string, relative node or shape shorthand.
pub(super) fn elements(v: Option<&F>, c: &KindContext<'_>) -> Option<Style> {
    let v = v?;
    if !local(c) || v.pairs().len() != 1 {
        return None;
    }
    let mut segments = Vec::new();
    let mut open = false;
    for node in v.at("segments").items() {
        let n = |key| node.at(key).number().filter(|x| x.is_finite());
        // Exact arity rejects extra fields such as a relative-coordinate flag.
        let part = match (node.string("op")?, node.pairs().len()) {
            ("moveTo", 3) => {
                open = true;
                PathSegment::Move {
                    x: n("x")?,
                    y: n("y")?,
                }
            }
            ("lineTo", 3) if open => PathSegment::Line {
                x: n("x")?,
                y: n("y")?,
            },
            ("quadTo", 5) if open => PathSegment::Quadratic {
                x1: n("x1")?,
                y1: n("y1")?,
                x: n("x")?,
                y: n("y")?,
            },
            ("cubicTo", 7) if open => PathSegment::Cubic {
                x1: n("x1")?,
                y1: n("y1")?,
                x2: n("x2")?,
                y2: n("y2")?,
                x: n("x")?,
                y: n("y")?,
            },
            ("close", 1) if open => {
                open = false;
                PathSegment::Close
            }
            _ => return None,
        };
        segments.push(part);
    }
    (!segments.is_empty()).then(|| path(segments))
}
