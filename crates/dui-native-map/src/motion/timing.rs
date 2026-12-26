//! Source durations and clock modifiers. Repetition changes the clock,
//! never the number of materialized frames.
use super::*;

pub(super) fn amount(n: f64) -> F {
    if n == f64::INFINITY {
        text("infinite")
    } else {
        number(n)
    }
}

fn span(input: &str) -> Read<f64> {
    let read = |s: &str| match s.trim() {
        "" => Some(0.),
        t => t.parse::<f64>().ok().filter(|n| n.is_finite()),
    };
    let mut parts = input.split(':');
    let error = || gap("The duration is not known", input);
    let [h, m, s] = [(); 3].map(|_| parts.next().and_then(read));
    if parts.next().is_some() {
        return Err(error());
    }
    Ok((h.ok_or_else(error)? * 3600. + m.ok_or_else(error)? * 60. + s.ok_or_else(error)?) * 1000.)
}

pub(super) fn milliseconds(platform: &str, input: &F) -> Read<f64> {
    let value = input.at("value");
    if value.string("type") == Some("Duration") {
        if let Some(key) = value.at("unset").items().first().and_then(F::text) {
            return Err(gap("The duration is not known", key));
        }
        let mut total = 0.;
        for (k, v) in value.at("arguments").pairs() {
            let unit = match k.as_str() {
                "days" => 86400000.,
                "hours" => 3600000.,
                "minutes" => 60000.,
                "seconds" => 1000.,
                "milliseconds" => 1.,
                "microseconds" => 0.001,
                _ => return Err(gap("The duration is not known", k)),
            };
            let count = v
                .number()
                .or_else(|| {
                    v.text()?
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                })
                .ok_or_else(|| gap("The duration is not known", k))?;
            total += count * unit
        }
        return Ok(total);
    }
    let unit = input.string("unit");
    if unit == Some("timeSpan")
        && let Some(s) = value.text()
    {
        return span(s);
    }
    let time = numeric(platform, value, input.string("what").unwrap_or_default())?;
    Ok(if unit == Some("s") {
        time * 1000.
    } else {
        time
    })
}

fn speed_curve(curve: &mut F, speed: f64) {
    let factor = |v: &mut F, key: &str, divide: bool, power: bool| {
        if let Some(n) = v.at(key).number() {
            let ratio = if power { speed * speed } else { speed };
            v.put(key, number(if divide { n / ratio } else { n * ratio }))
        }
    };
    match curve.string("kind") {
        Some("spring") => {
            factor(curve, "stiffness", false, true);
            factor(curve, "damping", false, false);
            factor(curve, "velocity", false, false);
            factor(curve, "stepMs", true, false)
        }
        Some("decay") => factor(curve, "rate", false, false),
        _ => {
            if let F::Record(entries) = curve {
                for (k, v) in entries {
                    if matches!(k.as_str(), "first" | "second" | "easing") {
                        speed_curve(v, speed)
                    }
                }
            }
        }
    }
}
pub(super) fn faster(input: &F) -> Read<F> {
    let speed = input
        .at("speed")
        .number()
        .filter(|n| *n > 0.)
        .ok_or("A speed that is not positive has no timing in the model")?;
    let mut timing = input.at("timing").clone();
    if let F::Record(entries) = &mut timing {
        for (k, v) in entries {
            match k.as_str() {
                "delayMs" | "durationMs" => {
                    *v = number(v.number().ok_or("The duration is not known")? / speed)
                }
                "easing" | "reverseEasing" => speed_curve(v, speed),
                _ => {}
            }
        }
    }
    let mut frames = input.at("curves").items().to_vec();
    for curve in &mut frames {
        speed_curve(curve, speed)
    }
    Ok(F::object([("timing", timing), ("curves", F::List(frames))]))
}

pub(super) fn repeated(input: &F) -> Read<F> {
    let mut timing = input.at("timing").clone();
    if timing.has("iterations") {
        return Err(gap("nestedRepeat", ""));
    }
    let duration = timing
        .at("durationMs")
        .number()
        .ok_or_else(|| gap("springLength", ""))?;
    let enabled = |k| input.at(k) == &F::Bool(true);
    let alternate = enabled("alternate");
    let delay = timing.at("delayMs").number().unwrap_or_default();
    let total = duration + delay;
    if delay != 0. && alternate && enabled("reversedDelay") {
        return Err(gap("reversedDelay", ""));
    }
    if delay != 0. && enabled("frames") {
        return Err("The delay before repeated keyframes has no place in the model".into());
    }
    timing.assign("delayMs", None);
    timing.put("durationMs", number(total));
    timing.put("iterations", input.at("count").clone());
    timing.assign("direction", alternate.then(|| text("alternate")).as_ref());
    if delay != 0. {
        let easing = timing
            .field("easing")
            .cloned()
            .unwrap_or_else(|| F::object([("kind", text("linear"))]));
        timing.put(
            "easing",
            F::object([
                ("kind", text("interval")),
                ("start", number(delay / total)),
                ("end", number(1.)),
                ("easing", easing),
            ]),
        );
    }
    if alternate
        && enabled("mirrored")
        && let Some(easing) = timing.field("easing")
    {
        timing.put("reverseEasing", curves::flipped(easing.clone()))
    }
    Ok(timing)
}
