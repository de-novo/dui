//! A pulled Flutter bar stays at its screen position. Its background
//! grows, a cover blurs, and the measured room caps the title's scale.
use super::*;

pub(super) fn property(name: &str, value: F) -> F {
    obj([("property", text(name)), ("value", value)])
}
pub(super) fn pixels(n: f64) -> F {
    obj([
        ("kind", text("length")),
        ("value", number(n)),
        ("unit", text("px")),
    ])
}
pub(super) fn amount(n: f64) -> F {
    obj([("kind", text("number")), ("value", number(n))])
}
pub(super) fn absolute() -> F {
    property(
        "position",
        obj([("kind", text("keyword")), ("value", text("absolute"))]),
    )
}
pub(super) fn scale(x: f64, y: f64) -> F {
    let operation = obj([("scale", obj([("x", number(x)), ("y", number(y))]))]);
    obj([
        ("kind", text("transforms")),
        ("operations", F::List(vec![operation])),
    ])
}
fn blur() -> F {
    let mut style = vec![absolute()];
    for edge in ["top", "right", "bottom", "left"] {
        style.push(property(edge, pixels(0.)));
    }
    obj([
        ("id", text("blur")),
        ("place", text("inside")),
        ("style", F::List(style)),
    ])
}

enum Effect {
    Grow(f64),
    Blur,
    Fade,
    Magnify(f64, f64),
}
impl Effect {
    fn read(v: &F, name: &str) -> Read<(Self, &'static str, f64)> {
        let extent = v.at("extent").number();
        Ok(match name {
            "grow" => (
                Self::Grow(extent.ok_or("The height of the bar at rest is not known")?),
                "height",
                0.05,
            ),
            "blur" => (Self::Blur, "backdropBlur", 0.02),
            "fade" => (Self::Fade, "opacity", 0.001),
            "magnify" => {
                let extent =
                    extent.ok_or("The height of the title's place at rest is not known")?;
                let width = |key| {
                    v.at(key)
                        .number()
                        .ok_or_else(|| gap("The width that bounds the title is not known", key))
                };
                let (container, content) = (width("container")?, width("content")?);
                if extent <= 0. || content <= 0. {
                    return Err(INVALID.into());
                }
                (
                    Self::Magnify(extent, (container / content).clamp(1., 1.1)),
                    "transform",
                    0.0002,
                )
            }
            _ => return Err(INVALID.into()),
        })
    }
    fn at(&self, pull: f64) -> f64 {
        match *self {
            Self::Grow(n) => n + pull,
            Self::Blur => pull / 10.,
            Self::Fade => 1. - (pull / 100.).min(1.),
            Self::Magnify(extent, most) => (1. + 0.03 * pull / extent).min(most),
        }
    }
    fn value(&self, n: f64) -> F {
        match self {
            Self::Grow(_) | Self::Blur => pixels(n),
            Self::Fade => amount(n),
            Self::Magnify(..) => scale(n, n),
        }
    }
}

pub(super) fn run(v: &F, math: Math) -> Read<F> {
    let path = simulation::Movement::read(v.at("path"), math)?;
    let mut runs = vec![];
    for (name, mode) in v.at("effects").pairs() {
        if mode != &F::Bool(true)
            && !v.at("modes").items().iter().filter_map(F::text).any(|s| {
                s.rsplit_once('.')
                    .is_some_and(|(_, suffix)| Some(suffix) == mode.text())
            })
        {
            continue;
        }
        let (effect, property, rest) = Effect::read(v, name)?;
        let series = sample(
            |t| Ok(effect.at((-path.at(t)?).max(0.))),
            effect.at(0.),
            rest,
            None,
        )?;
        if series.ms == 0. {
            continue;
        }
        let track = obj([
            ("property", text(property)),
            ("keyframes", series.values(|n| Ok(effect.value(n)))?),
        ]);
        let mut run = obj([]);
        if matches!(effect, Effect::Blur) {
            run.put("part", blur());
        }
        run.put("timing", timing(series.ms, "none"));
        run.put("tracks", F::List(vec![track]));
        runs.push(run);
    }
    Ok(F::List(runs))
}
