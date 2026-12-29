//! Path effects of a paint (Compose and Android `PathEffect`): the outline a stroke
//! follows, changed before it is drawn. Compose documents what they are for, not their
//! curves. Measured with Compose Multiplatform 1.13
//! (rules/controls/measured/compose-drawing.v1.json):
//! - a corner of the radius r starts r before the corner and ends r after it, or halfway
//!   along a line shorter than 2r, as a quadratic curve whose control point is the corner.
//!   Only lines are cut;
//! - stamps stand at `advance` steps from the start of every contour, moved back by the
//!   phase, and the last one starts before the end of the contour;
//! - translate puts the origin of the stamp on the line, rotate also turns it by the
//!   direction there, and morph bends it along the line;
//! - stamps are filled, whatever the style of the paint.
use super::filters::hypot;
use super::read::*;
use crate::FactValue as V;
use crate::drawing::geometry::{
    Contour, Entry, Point as P, end, flatten, measured, parameter, point_at, segments, subpaths,
    trim,
};
use dui_core::source_model::DrawSegment as S;

const MOST_STAMPS: usize = 4096;
/// The parts a line of a morphed stamp is bent in.
const BENDS: usize = 8;

/// What an effect makes of an outline. `filled` once stamps replaced the line, `dash`
/// while a dash is still the stroke's own.
pub struct Made {
    pub segments: Vec<S>,
    pub dash: Option<V>,
    pub filled: bool,
}

fn quad(corner: P, step: P) -> S {
    let P { x, y } = corner.plus(step);
    S::Quad {
        x1: corner.x,
        y1: corner.y,
        x,
        y,
    }
}

/// The outline with the corners between its lines rounded.
pub fn corners(input: &[S], radius: f64) -> Vec<S> {
    if radius.is_nan() || radius <= 0. {
        return input.to_vec();
    }
    segments(
        subpaths(input)
            .into_iter()
            .map(|c| rounded(c, radius))
            .collect(),
    )
}
fn rounded(path: Contour, radius: f64) -> Contour {
    let entries: Vec<_> = lengths(&path);
    let Some(last) = entries.last().map(|e| e.part.clone()) else {
        return path;
    };
    let mut parts = vec![];
    let mut start = path.start;
    let mut first = None;
    for (index, Entry { from, part, .. }) in entries.into_iter().enumerate() {
        if !matches!(part, S::Line { .. }) {
            parts.push(part);
            continue;
        }
        let (from, to) = (from, end(&part));
        let run = to.delta(from);
        let length = hypot(run.x, run.y);
        let share = if length <= 2. * radius {
            0.5
        } else {
            radius / length
        };
        let step = run.times(share);
        if index == 0 {
            first = Some(step);
            if path.closed {
                start = from.plus(step)
            } else {
                parts.push(from.plus(step).line())
            }
        } else {
            parts.push(quad(from, step))
        }
        if share != 0.5 {
            parts.push(to.delta(step).line())
        }
    }
    if let Some(first) = first.filter(|_| path.closed) {
        parts.push(quad(end(&last), first))
    } else if matches!(last, S::Line { .. }) {
        parts.push(last)
    }
    Contour {
        start,
        parts,
        closed: path.closed,
    }
}
fn lengths(path: &Contour) -> Vec<Entry> {
    let mut entries = measured(path);
    entries.retain(|e| e.length > 0.);
    entries
}

/// The point of a contour at a length along it, and the direction there.
fn along(entries: &[Entry], at: f64) -> Option<(P, f64, f64)> {
    let mut rest = at.max(0.);
    let mut entry = entries.first()?;
    for next in entries {
        entry = next;
        if rest <= next.length {
            break;
        }
        rest -= next.length;
    }
    let Entry { from, part, length } = entry;
    let t = parameter(*from, part, rest.min(*length), *length);
    let a = point_at(*from, part, (t - 1e-4).max(0.));
    let run = point_at(*from, part, (t + 1e-4).min(1.)).delta(a);
    let whole = hypot(run.x, run.y);
    Some((point_at(*from, part, t), run.x / whole, run.y / whole))
}

/// Every point of a segment moved by `map`.
fn mapped(input: &[S], map: impl Fn(P) -> P) -> Vec<S> {
    let mut out = input.to_vec();
    crate::drawing::moves::map(&mut out, map);
    out
}

/// The stamp as short lines, which a morph can bend.
fn bendable(stamp: &[S]) -> Vec<S> {
    let bent = |path: Contour| Contour {
        parts: measured(&path)
            .iter()
            .flat_map(|e| {
                (1..=BENDS).map(|at| point_at(e.from, &e.part, at as f64 / BENDS as f64).line())
            })
            .collect(),
        ..path
    };
    segments(
        subpaths(&flatten(stamp, 0.05))
            .into_iter()
            .map(bent)
            .collect(),
    )
}

/// How far a pattern is moved back along the line.
fn phase(v: &V) -> Read<f64> {
    let phase = number_or(v, "phase", 0.);
    if phase.is_finite() {
        Ok(phase)
    } else {
        invalid("the phase of a path effect is not a number")
    }
}

/// The stamps along an outline.
pub fn stamps(input: &[S], stamp: &[S], v: &V) -> Read<Vec<S>> {
    let advance = number(v, "advance");
    if advance.is_nan() || advance <= 0. {
        return unmodeled("stamps without an advance are not drawn");
    }
    let style = v.field("style");
    let kind = style.and_then(V::text).unwrap_or_default();
    if !matches!(kind, "translate" | "rotate" | "morph") {
        return unmodeled(format!("the stamp style {} is not modeled", said(style)));
    }
    let own = segments(subpaths(stamp));
    let own = if kind == "morph" { bendable(&own) } else { own };
    let phase = phase(v)?;
    let mut out = vec![];
    let mut count = 0;
    for path in subpaths(input) {
        let entries = lengths(&path);
        let whole: f64 = entries.iter().map(|e| e.length).sum();
        let mut at = (-phase).rem_euclid(advance);
        while at < whole {
            count += 1;
            if count > MOST_STAMPS {
                return unmodeled(format!("more than {MOST_STAMPS} stamps are not drawn"));
            }
            let Some((origin, cos, sin)) = along(&entries, at) else {
                break;
            };
            out.extend(mapped(&own, |p| match kind {
                "translate" => origin.plus(p),
                "rotate" => P {
                    x: origin.x + p.x * cos - p.y * sin,
                    y: origin.y + p.x * sin + p.y * cos,
                },
                _ => along(&entries, at + p.x).map_or(p, |(o, cos, sin)| P {
                    x: o.x - p.y * sin,
                    y: o.y + p.y * cos,
                }),
            }));
            at += advance;
        }
    }
    Ok(out)
}

/// The outline cut into its dashes.
fn dashed(input: Vec<S>, v: &V) -> Read<Vec<S>> {
    let Some(intervals) = list(v, "intervals") else {
        return invalid("the intervals of a dash were not recorded");
    };
    let intervals: Vec<_> = intervals
        .iter()
        .map(|n| n.number().unwrap_or(f64::NAN))
        .collect();
    let cycle: f64 = intervals.iter().sum();
    if !cycle.is_finite() {
        return invalid("an interval of a dash is not a number");
    }
    if cycle <= 0. {
        return Ok(input);
    }
    let phase = phase(v)?;
    let mut out = vec![];
    for path in subpaths(&input) {
        let whole: f64 = measured(&path).iter().map(|e| e.length).sum();
        if whole.is_nan() || whole <= 0. || whole / cycle > MOST_STAMPS as f64 {
            continue;
        }
        let own: Vec<_> = path.segments().collect();
        let mut at = -phase.rem_euclid(cycle);
        while at < whole {
            for (index, length) in intervals.iter().enumerate() {
                if index % 2 == 0 && at + length > 0. && at < whole {
                    out.extend(trim(&own, at / whole, (at + length) / whole))
                }
                at += length;
            }
        }
    }
    Ok(out)
}

pub fn made(input: Vec<S>, effect: &V) -> Read<Made> {
    let kind = effect.field("kind");
    let only = |segments| Made {
        segments,
        dash: None,
        filled: false,
    };
    match kind.and_then(V::text).unwrap_or_default() {
        "dash" => Ok(Made {
            dash: Some(effect.clone()),
            ..only(input)
        }),
        "corner" => Ok(only(corners(&input, number(effect, "radius")))),
        "stamped" => {
            let (stamp, _) = super::shape::path(part(effect, "shape"), false)?;
            Ok(Made {
                filled: true,
                ..only(stamps(&input, &stamp, effect)?)
            })
        }
        "chain" => {
            let inner = made(input, part(effect, "inner"))?;
            let line = match &inner.dash {
                Some(dash) => dashed(inner.segments, dash)?,
                None => inner.segments,
            };
            let outer = made(line, part(effect, "outer"))?;
            Ok(Made {
                filled: outer.filled || inner.filled,
                ..outer
            })
        }
        _ => unmodeled(format!("the path effect {} is not modeled", said(kind))),
    }
}
