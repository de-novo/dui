use super::{Contour, Point as P, S, end, subpaths};
use serde::Serialize;

// Gauss–Legendre quadrature, symmetric about zero.
const NODES: [[f64; 2]; 4] = include!("../../../../../rules/path-quadrature.v1.json");

#[derive(Serialize)]
pub struct Entry {
    pub from: P,
    pub part: S,
    pub length: f64,
}

fn controls(s: &S) -> Option<(P, Option<P>)> {
    match *s {
        S::Cubic { x1, y1, x2, y2, .. } => Some((P { x: x1, y: y1 }, Some(P { x: x2, y: y2 }))),
        S::Quad { x1, y1, .. } => Some((P { x: x1, y: y1 }, None)),
        S::Move { .. } | S::Line { .. } | S::Arc { .. } | S::Close => None,
    }
}

pub fn point_at(a: P, s: &S, t: f64) -> P {
    let d = end(s);
    let u = 1. - t;
    match controls(s) {
        None => a.plus(d.delta(a).times(t)),
        Some((b, None)) => a
            .times(u * u)
            .plus(b.times(2. * u * t))
            .plus(d.times(t * t)),
        Some((b, Some(c))) => a
            .times(u * u * u)
            .plus(b.times(3. * u * u * t))
            .plus(c.times(3. * u * t * t))
            .plus(d.times(t * t * t)),
    }
}

fn derivative(a: P, s: &S, t: f64) -> P {
    let d = end(s);
    let u = 1. - t;
    match controls(s) {
        None => d.delta(a),
        Some((b, None)) => b.delta(a).times(2. * u).plus(d.delta(b).times(2. * t)),
        Some((b, Some(c))) => b
            .delta(a)
            .times(3. * u * u)
            .plus(c.delta(b).times(6. * u * t))
            .plus(d.delta(c).times(3. * t * t)),
    }
}

fn length_to(a: P, s: &S, to: f64) -> f64 {
    if matches!(s, S::Line { .. }) {
        return to * end(s).delta(a).length();
    }
    let speed = |t| derivative(a, s, t).length();
    let mut total = 0.;
    for i in 0..16 {
        let (lo, hi) = (f64::from(i) / 16. * to, f64::from(i + 1) / 16. * to);
        let (mid, half) = ((lo + hi) / 2., (hi - lo) / 2.);
        for [x, w] in NODES {
            total += w * half * (speed(mid - half * x) + speed(mid + half * x));
        }
    }
    total
}

pub fn parameter(a: P, s: &S, length: f64, whole: f64) -> f64 {
    if whole == 0. {
        return 0.;
    }
    if matches!(s, S::Line { .. }) {
        return length / whole;
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.;
        if length_to(a, s, mid) < length {
            lo = mid
        } else {
            hi = mid
        }
    }
    (lo + hi) / 2.
}

impl Entry {
    fn section(&self, lo: f64, hi: f64) -> (P, S) {
        let (p, s) = (self.from, &self.part);
        let t = |l| parameter(p, s, l, self.length);
        let (a, b) = (t(lo), t(hi));
        let (start, finish) = (point_at(p, s, a), point_at(p, s, b));
        let P { x, y } = finish;
        let handle = |at, div| derivative(p, s, at).times(b - a).divided(div);
        let part = match controls(s) {
            None => finish.line(),
            Some((_, None)) => {
                let h = start.plus(handle(a, 2.));
                S::Quad {
                    x1: h.x,
                    y1: h.y,
                    x,
                    y,
                }
            }
            Some((_, Some(_))) => {
                let k = start.plus(handle(a, 3.));
                let l = finish.delta(handle(b, 3.));
                S::Cubic {
                    x1: k.x,
                    y1: k.y,
                    x2: l.x,
                    y2: l.y,
                    x,
                    y,
                }
            }
        };
        (start, part)
    }
}

impl P {
    pub fn divided(self, d: f64) -> Self {
        Self {
            x: self.x / d,
            y: self.y / d,
        }
    }
}

pub fn measured(path: &Contour) -> Vec<Entry> {
    let mut from = path.start;
    let closing = (path.closed && path.last() != from).then(|| from.line());
    path.parts
        .iter()
        .cloned()
        .chain(closing)
        .map(|part| {
            let length = length_to(from, &part, 1.);
            let start = std::mem::replace(&mut from, end(&part));
            Entry {
                from: start,
                part,
                length,
            }
        })
        .collect()
}

pub fn length(input: &[S]) -> f64 {
    subpaths(input)
        .iter()
        .flat_map(measured)
        .map(|e| e.length)
        .sum()
}

pub fn contours(input: &[S]) -> usize {
    subpaths(input)
        .iter()
        .filter(|c| measured(c).iter().any(|e| e.length > 0.))
        .count()
}

pub fn trim(input: &[S], from: f64, to: f64) -> Vec<S> {
    let (from, to) = (from.clamp(0., 1.), to.clamp(0., 1.));
    if to <= from {
        return vec![];
    }
    let paths = subpaths(input);
    let all = paths.iter().map(measured).collect::<Vec<_>>();
    let total = all.iter().flatten().map(|e| e.length).sum::<f64>();
    let (a, b) = (from * total, to * total);
    let mut result = vec![];
    let mut at = 0.;
    for (path, entries) in paths.into_iter().zip(all) {
        let begin = at;
        let length = entries.iter().map(|e| e.length).sum::<f64>();
        at += length;
        if at <= a || begin >= b || length == 0. {
            continue;
        }
        if begin >= a && at <= b {
            result.extend(path.segments());
            continue;
        }
        let mut offset = begin;
        let mut first = true;
        for entry in entries {
            let lo = offset;
            offset += entry.length;
            if offset <= a || lo >= b || entry.length == 0. {
                continue;
            }
            let (start, piece) = entry.section((a - lo).max(0.), (b - lo).min(entry.length));
            if first {
                result.push(start.start());
                first = false
            }
            result.push(piece);
        }
    }
    result
}

pub fn flatten(input: &[S], tolerance: f64) -> Vec<S> {
    let mut out = vec![];
    let distance = |a: P, b: P, c: P| a.delta(b.times(2.)).plus(c).length();
    for path in subpaths(input) {
        let mut from = path.start;
        out.push(from.start());
        for s in path.parts {
            let to = end(&s);
            let reach = match controls(&s) {
                None => {
                    out.push(s);
                    from = to;
                    continue;
                }
                Some((b, None)) => distance(from, b, to) / 4.,
                Some((b, Some(c))) => 0.75 * distance(from, b, c).max(distance(b, c, to)),
            };
            let n = (reach / tolerance.max(0.001)).sqrt().ceil().max(1.) as usize;
            out.extend((1..=n).map(|i| point_at(from, &s, i as f64 / n as f64).line()));
            from = to;
        }
        if path.closed {
            out.push(S::Close)
        }
    }
    out
}
