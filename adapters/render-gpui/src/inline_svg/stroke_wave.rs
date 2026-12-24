//! Strokes drawn as a wave along their outline (Compose `WavyProgressIndicator`): every
//! point of the outline moves along its normal by `amplitude · sin(2π s / wavelength)`,
//! where `s` is the distance along the outline from its start. The sibling strokes that
//! wave, computed from the outline the first pass measured.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use usvg::tiny_skia_path::{Path, PathSegment, Point};

use super::SvgWalk;
use super::stroke_apart;

/// Points per wavelength, and the longest step between two points in user units.
const PER_WAVE: f64 = 32.0;
const LONGEST_STEP: f64 = 0.5;
/// Points a curve is flattened into before the wave is laid over it.
const CURVE_STEPS: usize = 32;

/// Takes a wavy stroke off the element and returns the sibling that draws it, or asks the
/// first pass to measure the outline.
pub(super) fn split(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    dom_id: Option<&str>,
    walk: &mut SvgWalk,
) -> Option<String> {
    let amplitude = number(attrs.remove("stroke-wave-amplitude"));
    let wavelength = number(attrs.remove("stroke-wave-length"));
    let (amplitude, wavelength) = (amplitude?, wavelength?);
    if amplitude <= 0.0 || wavelength <= 0.0 || !stroke_apart::stroked(attrs) {
        return None;
    }
    let issue = |walk: &mut SvgWalk, reason: String| {
        walk.issues.push(("strokeWaveAmplitude".into(), reason));
        None
    };
    if let Some(reason) = stroke_apart::refusal(tag, attrs) {
        return issue(walk, format!("a wavy stroke {reason}"));
    }
    let Some(id) = dom_id else {
        return issue(walk, "the element with a wavy stroke has no id".into());
    };
    let Some((path, _)) = walk.outlines.get(id).cloned() else {
        stroke_apart::request(walk, id);
        return None;
    };
    let own = stroke_apart::own_transform(attrs);
    let stroke = stroke_apart::take_stroke(attrs, 1.0);
    Some(format!(
        "<g{own}><path d=\"{}\" fill=\"none\"{stroke}/></g>",
        wave(&path, amplitude, wavelength)
    ))
}

fn number(text: Option<String>) -> Option<f64> {
    text?.trim().parse().ok()
}

/// The outline's subpaths as polylines.
fn polylines(path: &Path) -> Vec<Vec<(f64, f64)>> {
    let mut lines: Vec<Vec<(f64, f64)>> = Vec::new();
    let point = |p: Point| (f64::from(p.x), f64::from(p.y));
    let mut current = (0.0, 0.0);
    let mut start = (0.0, 0.0);
    for segment in path.segments() {
        let last = |lines: &mut Vec<Vec<(f64, f64)>>| {
            if lines.is_empty() {
                lines.push(vec![current]);
            }
            lines.len() - 1
        };
        match segment {
            PathSegment::MoveTo(p) => {
                current = point(p);
                start = current;
                lines.push(vec![current]);
            }
            PathSegment::LineTo(p) => {
                let index = last(&mut lines);
                current = point(p);
                lines[index].push(current);
            }
            PathSegment::QuadTo(c, p) => {
                let index = last(&mut lines);
                let (c, p) = (point(c), point(p));
                for step in 1..=CURVE_STEPS {
                    let t = step as f64 / CURVE_STEPS as f64;
                    let u = 1.0 - t;
                    lines[index].push((
                        u * u * current.0 + 2.0 * u * t * c.0 + t * t * p.0,
                        u * u * current.1 + 2.0 * u * t * c.1 + t * t * p.1,
                    ));
                }
                current = p;
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let index = last(&mut lines);
                let (c1, c2, p) = (point(c1), point(c2), point(p));
                for step in 1..=CURVE_STEPS {
                    let t = step as f64 / CURVE_STEPS as f64;
                    let u = 1.0 - t;
                    let at = |a: f64, b: f64, c: f64, d: f64| {
                        u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                    };
                    lines[index].push((
                        at(current.0, c1.0, c2.0, p.0),
                        at(current.1, c1.1, c2.1, p.1),
                    ));
                }
                current = p;
            }
            PathSegment::Close => {
                let index = last(&mut lines);
                lines[index].push(start);
                current = start;
            }
        }
    }
    lines
}

/// Path data of the wave laid over the outline.
fn wave(path: &Path, amplitude: f64, wavelength: f64) -> String {
    let step = (wavelength / PER_WAVE).min(LONGEST_STEP);
    let mut out = String::new();
    for line in polylines(path) {
        let mut travelled = 0.0;
        let mut first = true;
        for pair in line.windows(2) {
            let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
            let length = (x1 - x0).hypot(y1 - y0);
            if length == 0.0 {
                continue;
            }
            // The normal turns the direction a quarter turn clockwise in y-down space.
            let (nx, ny) = (-(y1 - y0) / length, (x1 - x0) / length);
            let steps = (length / step).ceil().max(1.0) as usize;
            let begin = usize::from(!first);
            for index in begin..=steps {
                let t = index as f64 / steps as f64;
                let s = travelled + t * length;
                let offset = amplitude * (std::f64::consts::TAU * s / wavelength).sin();
                let (x, y) = (
                    x0 + t * (x1 - x0) + nx * offset,
                    y0 + t * (y1 - y0) + ny * offset,
                );
                let _ = write!(out, "{}{x} {y}", if first { 'M' } else { 'L' });
                first = false;
            }
            travelled += length;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_outline_waves_across_its_normal() {
        let mut builder = usvg::tiny_skia_path::PathBuilder::new();
        builder.move_to(0.0, 10.0);
        builder.line_to(40.0, 10.0);
        let path = builder.finish().expect("path");
        let data = wave(&path, 3.0, 20.0);
        let points: Vec<(f64, f64)> = data
            .split(['M', 'L'])
            .filter(|part| !part.is_empty())
            .map(|part| {
                let mut numbers = part.split(' ').map(|n| n.parse::<f64>().expect("number"));
                (numbers.next().expect("x"), numbers.next().expect("y"))
            })
            .collect();
        let at = |x: f64| {
            points
                .iter()
                .find(|point| (point.0 - x).abs() < 1e-9)
                .map(|point| point.1)
                .expect("sample")
        };
        // A quarter wavelength in, the wave is one amplitude below the outline (y down);
        // half a wavelength in, it crosses the outline again.
        assert!((at(5.0) - 13.0).abs() < 1e-9);
        assert!((at(10.0) - 10.0).abs() < 1e-9);
        assert!((at(15.0) - 7.0).abs() < 1e-9);
    }
}
