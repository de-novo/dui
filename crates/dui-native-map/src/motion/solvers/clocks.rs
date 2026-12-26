//! Durations, bounce and direct spring constants, and the clock of a fling.
use super::*;
use std::f64::consts::TAU;
const REST: f64 = 0.001;
const STIFFNESS: &str = "The spring has no stiffness or no duration";
const FRICTION: &str = "A friction that does not slow the movement has no end";

pub(super) fn damped(seconds: f64, ratio: f64, speed: f64, rest: f64) -> Read<f64> {
    if seconds <= 0. || ratio <= 0. || rest <= 0. {
        return Err(STIFFNESS.into());
    }
    let root = (1. - ratio * ratio).max(0.).sqrt();
    let swing = |w: f64| {
        if ratio < 1. {
            ((ratio * w - speed) / (w * root)) * (-ratio * w * seconds).exp()
        } else {
            (1. + (w - speed) * seconds) * (-w * seconds).exp()
        }
    };
    let (mut low, mut high) = (0., 1.);
    while finite(swing(high))? > rest {
        low = high;
        high = finite(high * 2.)?;
    }
    for _ in 0..80 {
        let middle = (low + high) / 2.;
        if swing(middle) > rest {
            low = middle
        } else {
            high = middle
        }
    }
    finite(high)
}
pub(super) fn frequency(v: &F) -> Read<f64> {
    damped(
        get(v, "seconds")?,
        get(v, "ratio")?,
        default(v, "speed", 0.)?,
        default(v, "rest", REST)?,
    )
}
fn constants(mass: f64, stiffness: f64, damping: f64) -> Read<F> {
    if stiffness <= 0. || !stiffness.is_finite() {
        return Err(STIFFNESS.into());
    }
    Ok(F::object([
        ("mass", number(finite(mass)?)),
        ("stiffness", number(stiffness)),
        ("damping", number(finite(damping)?)),
    ]))
}
fn from_frequency(w: f64, ratio: f64, mass: f64) -> Read<F> {
    constants(mass, mass * w * w, 2. * mass * ratio * w)
}
fn settling(seconds: f64, ratio: f64, speed: f64, rest: f64, critical: bool) -> Read<F> {
    if speed > 0. {
        return Err(gap("pastSpeed", ""));
    }
    if ratio <= 0. || (ratio > 1. && !critical) {
        return Err(gap("dampedDuration", ""));
    }
    let ratio = ratio.min(1.);
    from_frequency(damped(seconds, ratio, speed, rest)?, ratio, 1.)
}
pub(super) fn settle(v: &F) -> Read<F> {
    settling(
        get(v, "seconds")?,
        get(v, "ratio")?,
        default(v, "speed", 0.)?,
        default(v, "rest", REST)?,
        yes(v, "critical"),
    )
}

struct Call<'a> {
    platform: &'a str,
    rule: &'a F,
    values: &'a F,
}
impl<'a> Call<'a> {
    fn new(v: &'a F) -> Self {
        Self {
            platform: v.string("platform").unwrap_or_default(),
            rule: v.at("rule"),
            values: v.at("values"),
        }
    }
    fn value(&self, k: &str) -> Option<&F> {
        self.values.field(self.rule.string(k)?)
    }
    fn read(&self, key: &str) -> Read<f64> {
        let name = self.rule.string(key).unwrap_or(key);
        finite(numeric(self.platform, self.values.at(name), name)?)
    }
    fn optional(&self, key: &str, base: f64) -> Read<f64> {
        if self.value(key).is_some() {
            self.read(key)
        } else {
            Ok(base)
        }
    }
    fn spring(&self, seconds: f64, speed: f64) -> Read<F> {
        if self.value("dampedDuration").is_some() {
            return settling(
                self.read("dampedDuration")? * seconds,
                self.read("ratio")?,
                speed,
                self.optional("rest", REST)?,
                yes(self.rule, "critical"),
            );
        }
        if self.value("stiffness").is_some() {
            let k = self.read("stiffness")?;
            let mass = self.optional("mass", 1.)?;
            if k <= 0. {
                return Err(STIFFNESS.into());
            }
            if self.value("damping").is_some() {
                let mut damping = self.read("damping")?;
                if self.rule.has("capped") && self.value("capped") != Some(&F::Bool(true)) {
                    damping = damping.min(2. * (k * mass).sqrt());
                }
                return constants(mass, k, damping);
            }
            return from_frequency((k / mass).sqrt(), self.read("ratio")?, mass);
        }
        if self.value("response").is_some() {
            return from_frequency(
                TAU / (self.read("response")? * seconds),
                self.read("ratio")?,
                1.,
            );
        }
        if self.value("duration").is_none() {
            return Err(gap("noDuration", ""));
        }
        let bounce = self.optional("bounce", 0.)? + default(self.rule, "baseBounce", 0.)?;
        if bounce <= -1. {
            return Err("A bounce of −1 never arrives".into());
        }
        let ratio = if bounce < 0. {
            1. / (1. + bounce)
        } else {
            1. - bounce
        };
        from_frequency(TAU / (self.read("duration")? * seconds), ratio, 1.)
    }
}
pub(super) fn spring(v: &F) -> Read<F> {
    let call = Call::new(v);
    let speed = call.optional("velocity", 0.)?;
    let values = call.spring(get(v, "seconds")?, speed)?;
    let mut out = F::object([("kind", text("spring"))]);
    for (k, n) in values.pairs() {
        out.put(k, n.clone())
    }
    if speed != 0. {
        out.put("velocity", number(speed))
    }
    for (k, n) in call.rule.at("fixed").pairs() {
        out.put(k, n.clone())
    }
    Ok(out)
}
pub(super) fn friction(v: &F, fling: bool) -> Read<F> {
    let call = Call::new(v);
    let rule = call.rule;
    if fling {
        if call.value("velocity").is_none() {
            return Err(gap("flingSpeed", ""));
        }
        let speed = call.read("velocity")?;
        // Android's pull in density-independent pixels at 160 per inch.
        let drag = call.read("friction")? * (9.80665 * 39.37 * 160. * 0.84);
        if speed == 0. {
            return Ok(F::object([
                ("timing", F::object([("durationMs", number(0.))])),
                ("distance", number(0.)),
            ]));
        }
        if drag <= 0. {
            return Err(FRICTION.into());
        }
        let exponent = 0.78_f64.ln() / 0.9_f64.ln();
        let strength = (0.35 * speed.abs() / drag).ln() / (exponent - 1.);
        let duration = finite(1000. * strength.exp() * default(rule, "stretch", 1.)?)?;
        let ms = if yes(rule, "wholeMs") {
            duration.floor()
        } else {
            duration
        };
        let distance = finite(speed.signum() * drag * (exponent * strength).exp())?;
        return Ok(F::object([
            ("timing", F::object([("durationMs", number(ms))])),
            ("distance", number(distance)),
            ("moving", F::Bool(true)),
        ]));
    }
    if yes(v, "steady") {
        return Err("A steady loss of speed besides the friction has no form in the model".into());
    }
    let parameter = |key: &str| {
        let field = rule.at(key);
        let written = call.value(key).filter(|n| **n != F::Null).unwrap_or(field);
        numeric(call.platform, written, field.text().unwrap_or_default())
    };
    let rate = if rule.has("drag") {
        -parameter("drag")?.ln() * default(rule, "perSecond", 1.)?
    } else {
        get(rule, "rate")?
            * if rule.has("multiplier") {
                parameter("multiplier")?
            } else {
                1.
            }
    };
    if rate <= 0. || !rate.is_finite() {
        return Err(FRICTION.into());
    }
    let easing = F::object([("kind", text("decay")), ("rate", number(rate))]);
    let mut out = F::object([("timing", F::object([("easing", easing)]))]);
    if call.value("velocity").is_some() {
        out.put("distance", number(finite(call.read("velocity")? / rate)?))
    }
    Ok(out)
}
