//! Sample a device outline at the recorded transition phases, then retain
//! only frames whose displacement across the curve exceeds a tenth of a point.
use super::*;
use crate::drawing::{
    shapes::{Radius, Rect},
    superellipse,
};
use dui_core::source_model::DrawSegment;

fn endpoint(segment: &DrawSegment) -> (f64, f64) {
    match *segment {
        DrawSegment::Move { x, y }
        | DrawSegment::Line { x, y }
        | DrawSegment::Cubic { x, y, .. }
        | DrawSegment::Quad { x, y, .. } => (x, y),
        DrawSegment::Arc { .. } | DrawSegment::Close => (f64::NAN, f64::NAN),
    }
}

fn miss(outline: &[DrawSegment], start: &[DrawSegment], end: &[DrawSegment], t: f64) -> f64 {
    let mut far: f64 = 0.;
    for (index, segment) in outline.iter().enumerate() {
        if let DrawSegment::Cubic { x, y, x2, y2, .. } = segment {
            let (Some(first), Some(last)) = (start.get(index), end.get(index)) else {
                return f64::INFINITY;
            };
            let (a, b) = endpoint(first);
            let (c, d) = endpoint(last);
            let (dx, dy) = (a + (c - a) * t - x, b + (d - b) * t - y);
            let (along, up) = (x - x2, y - y2);
            let distance = (dx * up - dy * along).abs() / along.hypot(up);
            if distance.is_nan() {
                far = distance;
            } else if !far.is_nan() {
                far = far.max(distance);
            }
        }
    }
    far
}

pub(super) fn cut(v: &F) -> Read<F> {
    const STEPS: usize = 32;
    let rect = Rect {
        left: 0.,
        top: 0.,
        right: get(v, "width")?,
        bottom: get(v, "height")?,
    };
    let rule = v.at("rounds");
    let device = rule.at("device");
    let r = get(v, "room")? * get(device, "share")?;
    let top = if r > get(device, "over")? { r } else { 0. };
    let to = get(rule, "to")?;
    let at = |i: usize| i as f64 / STEPS as f64;
    let outlines = (0..=STEPS)
        .map(|index| {
            let covered = if v.string("phase") == Some("exit") {
                at(index)
            } else {
                1. - at(index)
            };
            let corners = [top, top, 0., 0.].map(|initial| {
                let radius = (initial + (to - initial) * covered).max(0.1);
                Radius {
                    x: radius,
                    y: radius,
                }
            });
            superellipse::outline(rect, corners).ok_or(INVALID)
        })
        .collect::<Result<Vec<_>, _>>()?;
    // Some aspect ratios produce different counts of cubic pieces.
    // Preserve the host projection failure when a required endpoint is absent.
    let missing = std::cell::Cell::new(false);
    let keep = rows::keep(outlines.len(), 0.1, |i, a, b| {
        let distance = miss(
            &outlines[i],
            &outlines[a],
            &outlines[b],
            (at(i) - at(a)) / (at(b) - at(a)),
        );
        if distance == f64::INFINITY {
            missing.set(true);
        }
        distance
    })?;
    if missing.get() {
        return Ok(F::Null);
    }
    let mut frames = vec![];
    for i in keep {
        let segments: F =
            serde_json::from_slice(&serde_json::to_vec(&outlines[i]).map_err(|_| INVALID)?)
                .map_err(|_| INVALID)?;
        let path = F::object([("segments", segments)]);
        let shape = F::object([("path", path)]);
        let clips = F::List(vec![F::object([("shape", shape)])]);
        let value = F::object([("kind", text("clipShape")), ("clips", clips)]);
        frames.push(F::object([("offset", number(at(i))), ("value", value)]));
    }
    if v.string("phase") == Some("enter") {
        frames.push(F::object([
            ("offset", number(1.)),
            (
                "value",
                F::object([("kind", text("keyword")), ("value", text("none"))]),
            ),
        ]));
    }
    let track = F::object([
        ("property", text("clipShape")),
        ("keyframes", F::List(frames)),
    ]);
    Ok(F::object([("tracks", F::List(vec![track]))]))
}
