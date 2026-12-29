//! Pick an anchor or the final page independently of the spring sampler.
use super::*;

fn closest(anchors: &[f64], place: f64, up: Option<bool>) -> Option<f64> {
    let mut best = f64::INFINITY;
    let mut found = None;
    for &anchor in anchors {
        let delta = match up {
            None => (place - anchor).abs(),
            Some(true) => anchor - place,
            Some(false) => place - anchor,
        };
        let distance = if delta < 0. { f64::INFINITY } else { delta };
        // The last candidate wins a tie, even outside the measured range.
        if distance <= best {
            best = distance;
            found = Some(anchor);
        }
    }
    found
}

pub(super) fn anchor(v: &F) -> Read<F> {
    let from = get(v, "from")?;
    let speed = observation(v, "velocity")?;
    let anchors = v
        .at("anchors")
        .items()
        .iter()
        .map(scalar)
        .collect::<Read<Vec<_>>>()?;
    let forward = speed > 0.;
    let target = if speed == 0. {
        closest(&anchors, from, None)
    } else if speed.abs() >= get(v, "minFlingDp")? * observation(v, "density")? {
        closest(&anchors, from, Some(forward))
    } else {
        if yes(v, "custom") {
            return Ok(text("custom"));
        }
        let left = closest(&anchors, from, Some(false));
        let right = closest(&anchors, from, Some(true));
        match (left, right) {
            (Some(a), Some(b)) => {
                let threshold = (a - b).abs() * get(v, "half")?;
                let past = ((if forward { a } else { b }) - from).abs() >= threshold;
                Some(if past == forward { b } else { a })
            }
            _ => None,
        }
    };
    Ok(target.map_or(F::Null, number))
}

pub(super) fn short(v: &F, distance: f64) -> Read<f64> {
    let pager = v.at("pages");
    let size = get(pager, "pageSize")?;
    let page = size + get(pager, "spacing")?;
    if page == 0. {
        return Ok(0.);
    }
    let first = ((fling::round(get(v, "from")?) - size) / page).floor() + 1.;
    let speed = observation(v, "velocity")?;
    let start = if speed < 0. { first + 1. } else { first };
    let count = get(pager, "count")?;
    let limit = default(pager, "limit", f64::INFINITY)?;
    let target = (start + (distance / page).trunc()).max(0.).min(count);
    let corrected = target
        .max((start - limit).max(0.))
        .min(start + limit)
        .max(0.)
        .min(count);
    let amount = ((corrected - start).abs() * page.abs() - page).max(0.);
    Ok(if amount == 0. {
        0.
    } else {
        amount * speed.signum()
    })
}

pub(super) fn bound(v: &F, place: f64, speed: f64) -> Read<f64> {
    let pager = v.at("pages");
    let size = get(pager, "pageSize")?;
    let step = size + get(pager, "spacing")?;
    let count = get(pager, "count")?.trunc().max(0.);
    let drag = observation(pager, "drag")?;
    let density = observation(v, "density")?;
    let forward = if drag.trunc() == 0. {
        speed >= 0.
    } else {
        drag <= 0.
    };
    let positions = pager.at("positions").items();
    let mut lower = f64::NEG_INFINITY;
    let mut upper = f64::INFINITY;
    let mut visit = |point: f64| {
        let offset = point - place;
        if offset <= 0. {
            lower = lower.max(offset);
        }
        if offset >= 0. {
            upper = upper.min(offset);
        }
    };
    if positions.is_empty() {
        // For evenly spaced pages only the two neighbouring indices matter.
        if count > 0. {
            let cursor = if step == 0. { 0. } else { place / step };
            for i in [cursor.floor(), cursor.ceil()] {
                visit(i.max(0.).min(count - 1.) * step);
            }
        }
    } else {
        for (index, position) in positions.iter().enumerate() {
            visit(index as f64 * step - scalar(position)?);
        }
    }
    if lower == f64::NEG_INFINITY {
        lower = upper;
    }
    if upper == f64::INFINITY {
        upper = lower;
    }
    let bounds = pager.at("bounds").items();
    if bounds
        .get(1)
        .and_then(F::number)
        .is_some_and(|end| place >= end)
    {
        upper = 0.;
        if forward {
            lower = 0.;
        }
    }
    if bounds
        .first()
        .and_then(F::number)
        .is_some_and(|start| place <= start)
    {
        lower = 0.;
        if !forward {
            upper = 0.;
        }
    }
    if speed.abs() >= get(v, "minFlingDp")? * density {
        return Ok(if speed > 0. { upper } else { lower });
    }
    let dragged = if size == 0. { 0. } else { drag / size };
    let ahead = forward != yes(pager, "rtl");
    if dragged.fract().abs()
        > numeric(
            v.string("platform").unwrap_or_default(),
            pager.at("threshold"),
            pager.string("name").unwrap_or_default(),
        )?
    {
        return Ok(if ahead { upper } else { lower });
    }
    if dragged.abs() >= ((56. * density).min(size / 2.) / size).abs() {
        return Ok(if ahead { lower } else { upper });
    }
    Ok(if lower.abs() < upper.abs() {
        lower
    } else {
        upper
    })
}
