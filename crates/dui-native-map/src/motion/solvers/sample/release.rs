//! Decide which leg of a release needs an SDK timing callback. In particular,
//! a stationary view never reads a decay or an unused spring.
use super::*;
use crate::motion::timing::amount;

pub(super) fn platform(v: &F) -> Read<F> {
    match v.text().unwrap_or_default() {
        "android" | "fuchsia" | "linux" | "windows" => Ok(text("ClampingScrollPhysics")),
        "iOS" | "macOS" => Ok(text("BouncingScrollPhysics")),
        name => Err(gap("The physics of the platform is not known", name)),
    }
}
pub(super) fn plan(v: &F) -> Read<F> {
    let p = observation(v, "place")?;
    let speed = observation(v, "velocity")?;
    let lo = observation(v, "low")?;
    let hi = observation(v, "high")?;
    let ratio = observation(v, "ratio")?;
    let threshold = 1. / (0.05 * ratio);
    let tolerance = obj([
        ("velocity", amount(threshold)),
        ("distance", amount(1. / ratio)),
        ("frame", amount(1. / observation(v, "refreshRate")?)),
    ]);
    let still = || Ok(obj([("kind", text("still"))]));
    let spring = |target: f64, velocity: f64| {
        Ok(obj([
            ("kind", text("spring")),
            ("end", amount(target)),
            ("velocity", amount(velocity)),
            ("tolerance", tolerance.clone()),
        ]))
    };
    let slow = speed.abs() < threshold;
    match v.string("kind") {
        Some("clamping") if p < lo => spring(lo, speed.max(0.)),
        Some("clamping") if p > hi => spring(hi, speed.min(0.)),
        Some("clamping") if slow || speed > 0. && p >= hi || speed < 0. && p <= lo => still(),
        Some("clamping") => Ok(obj([
            ("kind", text("clamp")),
            ("bound", amount(if speed > 0. { hi } else { lo })),
        ])),
        Some("bouncing") if slow && p >= lo && p <= hi => still(),
        Some("bouncing") => {
            let constant = match v.string("rate").unwrap_or("ScrollDecelerationRate.normal") {
                "ScrollDecelerationRate.normal" => 0.,
                "ScrollDecelerationRate.fast" => 1400.,
                rate => return Err(gap("The deceleration rate is not known", rate)),
            };
            Ok(obj([
                ("kind", text("bounce")),
                ("rubber", F::Bool(slow)),
                ("constantDeceleration", number(constant)),
                ("tolerance", tolerance),
            ]))
        }
        Some("page") => {
            let width = observation(v, "viewport").unwrap_or(f64::NAN);
            let shift = if speed < -threshold {
                -0.5
            } else if speed > threshold {
                0.5
            } else {
                0.
            };
            let target = fling::round(p / width + shift) * width;
            if target == p {
                still()
            } else {
                spring(target, speed)
            }
        }
        Some("none") => still(),
        _ => Err(gap(
            "The physics is not known",
            v.string("type").unwrap_or_default(),
        )),
    }
}

fn eased(curve: &F, t: f64, pow: fn(f64, f64) -> f64) -> Read<f64> {
    match curve.string("kind") {
        None | Some("linear") => Ok(t),
        Some("flipped") => Ok(1. - eased(curve.at("easing"), 1. - t, pow)?),
        Some("power") => Ok(pow(t, get(curve, "exponent")?)),
        Some(name) => Err(gap(
            "The curve of the fling is not one the edge can be found on",
            name,
        )),
    }
}

pub(super) fn end(v: &F, pow: fn(f64, f64) -> f64) -> Read<F> {
    let distance = observation(v, "distance")?;
    let delta = observation(v, "bound")? - observation(v, "place")?;
    if distance.abs() <= delta.abs() {
        return Ok(F::Null);
    }
    let way = delta / distance;
    let (mut low, mut high) = (0., 1.);
    for _ in 0..60 {
        let middle = (low + high) / 2.;
        if eased(v.at("easing"), middle, pow)? < way {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(number(high))
}
