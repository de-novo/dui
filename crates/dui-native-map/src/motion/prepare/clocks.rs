//! Keyframe positions and ordered animator indices. Equal times retain the
//! source order, including a span ending just as the next one starts.
use super::*;

pub(super) fn offsets(v: &F) -> Read<F> {
    let mut rows = Vec::new();
    let outside = "A keyframe lies outside the duration";
    for (index, f) in list(v.at("frames"))?.iter().enumerate() {
        let mut push = |offset: f64, previous: bool| -> Read<()> {
            if !(0.0..=1.0).contains(&offset) {
                return Err(outside.into());
            }
            rows.push((offset, index, previous));
            Ok(())
        };
        if yes(v, "spans") {
            let start = get(f, "relativeStartTime").map_err(|_| outside)?;
            push(start, true)?;
            push(
                start + get(f, "relativeDuration").map_err(|_| outside)?,
                false,
            )?;
        } else {
            let at = if f.at("atFraction") == &F::Null {
                get(f, "at").map_err(|_| outside)? / get(v, "durationMs").map_err(|_| outside)?
            } else {
                get(f, "atFraction").map_err(|_| outside)?
            };
            push(at, false)?;
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(F::List(
        rows.into_iter()
            .map(|(at, i, prev)| {
                F::object([
                    ("offset", number(at)),
                    ("index", number(i as f64)),
                    ("previous", F::Bool(prev)),
                ])
            })
            .collect(),
    ))
}

pub(super) fn durations(v: &F) -> Read<F> {
    let mut total = 0.;
    let mut times = vec![0.];
    for length in list(v)? {
        let n = scalar(length)?;
        if n < 0. {
            return Err(gap("noDuration", ""));
        }
        total = finite(total + n)?;
        times.push(total);
    }
    if total == 0. {
        return Err(gap("noDuration", ""));
    }
    Ok(F::object([
        ("total", number(total)),
        ("offsets", numbers(times.into_iter().map(|t| t / total))),
    ]))
}

pub(super) fn vector(v: &F) -> Read<F> {
    let reverse = yes(v, "reverse");
    let mut total: f64 = 0.;
    let mut rows = Vec::new();
    for (i, t) in list(v.at("times"))?.iter().enumerate() {
        let begin = default(t, "delayMs", 0.)?;
        let mut row = F::object([("index", number(i as f64))]);
        let sort_at = if reverse {
            if t.string("iterations") == Some("infinite") {
                return Err("An animated vector that repeats without end cannot run backwards: Android does not reverse it".into());
            }
            let runs = default(t, "iterations", 1.)?;
            let end = finite(begin + get(t, "durationMs")? * runs)?;
            total = total.max(end);
            let direction = if t.string("direction") != Some("alternate") {
                "reverse"
            } else if runs % 2. == 0. {
                "alternate"
            } else {
                "alternate-reverse"
            };
            row.put("direction", text(direction));
            end
        } else {
            begin
        };
        rows.push((sort_at, row));
    }
    if reverse {
        for (at, row) in &mut rows {
            *at = finite(total - *at)?;
            row.put("delayMs", number(*at));
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(F::List(rows.into_iter().map(|(_, row)| row).collect()))
}
