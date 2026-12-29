//! Relative positions, additive amounts and Core Animation repetition.
use super::*;

const MISSING: &str = "The value is added to one that only the running application has";
const CUT: &str = "The group cuts one of its animations in the middle";

pub(super) fn ends(v: &F) -> Read<F> {
    if !v.has("from") && !v.has("to") {
        return Err(
            "The distance starts from a value that only the running application has".into(),
        );
    }
    let by = get(v, "by")?;
    let (from, to) = if v.has("from") {
        let from = get(v, "from")?;
        (from, finite(from + by)?)
    } else {
        let to = get(v, "to")?;
        (finite(to - by)?, to)
    };
    Ok(F::object([("from", number(from)), ("to", number(to))]))
}

pub(super) fn placed(v: &F) -> Read<F> {
    let less = |x: &F, k: &str| {
        let origin = get(v.at("place"), k).map_err(|_| gap("absolutePlace", ""))?;
        finite(scalar(x)? - origin).map(number)
    };
    let mut out = Vec::new();
    for f in list(v.at("frames"))? {
        let amount = if let Some(val) = f.field("value") {
            if val.is_object() {
                F::object([
                    ("x", less(val.at("x"), "x")?),
                    ("y", less(val.at("y"), "y")?),
                ])
            } else {
                less(val, v.string("axis").unwrap_or_default())?
            }
        } else {
            F::Null
        };
        out.push(amount);
    }
    Ok(F::List(out))
}

// Keep the source point's coordinate order. Limit the total expanded
// coordinate count too, as each frame may itself contain nested points.
fn add(a: &F, b: &F, times: f64, left: &mut usize) -> Read<F> {
    *left = left.checked_sub(1).ok_or(LIMIT)?;
    if let (Some(x), Some(y)) = (a.number(), b.number()) {
        return finite(x + y * times).map(number);
    }
    if !a.is_object() || !b.is_object() {
        return Err("Only numbers and points add up".into());
    }
    let mut pairs = Vec::new();
    for (k, x) in a.pairs() {
        pairs.push((k.clone(), add(x, b.field(k).ok_or(MISSING)?, times, left)?))
    }
    Ok(F::Record(pairs))
}
pub(super) fn added(v: &F) -> Read<F> {
    let frames = list(v.at("frames"))?;
    if frames.iter().any(|f| !f.has("value")) {
        return Err(MISSING.into());
    }
    if !yes(v, "scale") {
        return Ok(F::Null);
    }
    let point = F::object([("x", number(1.)), ("y", number(1.))]);
    let one = number(1.);
    let mut left = MAX * 8;
    frames
        .iter()
        .map(|f| {
            let a = f.at("value");
            add(
                a,
                if a.number().is_some() { &one } else { &point },
                1.,
                &mut left,
            )
        })
        .collect::<Read<_>>()
        .map(F::List)
}

struct Clock {
    start: f64,
    length: f64,
    whole: usize,
    timing: F,
}
impl Clock {
    fn plan(v: &F, group: bool, legs: usize) -> Read<Option<Self>> {
        let t = v.at("timing");
        let count = if t.string("iterations") == Some("infinite") {
            f64::INFINITY
        } else {
            default(t, "iterations", 1.)? / legs as f64
        };
        if !group && count <= 1. {
            return Ok(None);
        }
        let duration = finite(get(t, "durationMs")? * legs as f64)?;
        if duration <= 0. {
            return Err(gap("noDuration", ""));
        }
        if group {
            let total = get(v, "total")?;
            if total <= 0. {
                return Err(gap("noDuration", ""));
            }
            let length = finite(duration / total)?;
            let start = finite(default(t, "delayMs", 0.)? / total)?;
            let count = count.min((1. - start) / length);
            let rounded = (count * 1e6).round() / 1e6;
            if start < 0. || rounded.fract() != 0. || rounded <= 0. {
                return Err(CUT.into());
            }
            return Ok(Some(Self {
                start,
                length,
                whole: rounded as usize,
                timing: F::Null,
            }));
        }
        if !count.is_finite() {
            return Err("The value grows with every repetition and never ends".into());
        }
        let whole = count.ceil();
        if whole > MAX as f64 {
            return Err(LIMIT.into());
        }
        let mut timing = F::object([("durationMs", number(finite(duration * whole)?))]);
        if count < whole {
            timing.put("iterations", number(count / whole))
        }
        Ok(Some(Self {
            start: 0.,
            length: 1. / whole,
            whole: whole as usize,
            timing,
        }))
    }
}

fn hold(offset: f64, index: usize, held: bool) -> F {
    F::object([
        ("offset", number(offset)),
        ("index", number(index as f64)),
        ("held", F::Bool(held)),
    ])
}
pub(super) fn repeat(v: &F, group: bool) -> Read<F> {
    let frames = list(v.at("frames"))?;
    if frames.is_empty() {
        return Err("The keyframes are not known".into());
    }
    let legs = if yes(v, "alternate") { 2 } else { 1 };
    let Some(clock) = Clock::plan(v, group, legs)? else {
        return Ok(F::Null);
    };
    let n = frames.len();
    if clock.whole > MAX / (n * legs) {
        return Err(LIMIT.into());
    }
    let end = if legs == 2 { 0 } else { n - 1 };
    let fill = v.at("timing").string("fill");
    let mut out = Vec::new();
    if group && clock.start > 0. {
        for at in [0., clock.start] {
            out.push(hold(at, 0, matches!(fill, Some("backwards" | "both"))))
        }
    }
    let mut left = MAX * 8;
    let mut offset = 0.;
    for i in 0..clock.whole {
        let begin = if group {
            clock.start + i as f64 * clock.length
        } else {
            i as f64 / clock.whole as f64
        };
        for k in 0..n * legs {
            let back = k >= n;
            let index = if back { n * 2 - 1 - k } else { k };
            let at = get(&frames[index], "offset")?;
            let pos = if back {
                0.5 + (1. - at) * 0.5
            } else {
                at / legs as f64
            };
            offset = finite(begin + pos * clock.length)?;
            let mut row = F::object([
                ("index", number(index as f64)),
                ("offset", number(offset)),
                ("back", F::Bool(back)),
            ]);
            if !group {
                let value = frames[index].field("value").ok_or(MISSING)?;
                let last = frames[end].field("value").ok_or(MISSING)?;
                row.put("value", add(value, last, i as f64, &mut left)?);
            }
            out.push(row);
        }
    }
    if group && offset < 1. - 1e-9 {
        for at in [offset, 1.] {
            out.push(hold(at, end, matches!(fill, Some("forwards" | "both"))))
        }
    }
    Ok(F::object([
        ("timing", clock.timing),
        ("frames", F::List(out)),
    ]))
}
