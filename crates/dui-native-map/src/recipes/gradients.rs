//! A declared gradient can supply the stops of another gradient. Keep
//! member order, repeated offsets and the SDK identity of each input color.
use super::*;

fn point(x: f64, y: f64) -> F {
    F::object([("x", number(x)), ("y", number(y))])
}
fn unit_point(v: &F) -> Option<F> {
    Some(point(scalar(v.at("x"))?, scalar(v.at("y"))?))
}
fn gradient(colors: F, stops: F) -> Option<F> {
    if colors.items().is_empty() || !colors.items().iter().all(|v| bytes(v).is_some()) {
        return None;
    }
    Some(F::object([("colors", colors), ("stops", stops)]))
}
fn stops(c: &Call<'_>) -> Option<F> {
    let mut colors = vec![];
    let mut offsets = vec![];
    let values = c.value("stops").items();
    if c.meta.at("stopTypes").items().len() != values.len() {
        return None;
    }
    for (value, tag) in values.iter().zip(c.meta.at("stopTypes").items()) {
        if tag.text() != Some("stop") {
            return None;
        }
        offsets.push(number(scalar(value.at("location"))?));
        colors.push(value.at("color").at("value").clone())
    }
    gradient(F::List(colors), F::List(offsets))
}

fn line(recipe: Recipe, c: &Call<'_>) -> Option<(F, &'static str)> {
    if matches!(recipe, Recipe::GradientStops) {
        return Some((stops(c)?, "stops"));
    }
    if !matches!(recipe, Recipe::GradientColors) && c.args.has("gradient") {
        if !matches!(c.tag("gradient"), Some("linearGradient" | "gradient")) {
            return None;
        }
        return Some((c.value("gradient").clone(), "gradient"));
    }
    if c.args.has("colors") || matches!(recipe, Recipe::GradientColors) {
        return Some((gradient(c.value("colors").clone(), F::Null)?, "colors"));
    }
    Some((stops(c)?, "stops"))
}

fn direction(value: &mut F, begin: F, end: F) {
    value.put("begin", begin);
    value.put("end", end)
}
fn radial(c: &Call<'_>, value: &mut F) -> Option<()> {
    value.put("center", unit_point(c.value("center"))?);
    for k in ["startRadius", "endRadius"] {
        if c.args.at(k).string("unit") != Some("dp") {
            return None;
        }
        value.put(k, number(c.value(k).number()?))
    }
    Some(())
}
fn elliptical(c: &Call<'_>, value: &mut F) -> Option<()> {
    let center = if c.args.has("center") {
        unit_point(c.value("center"))?
    } else {
        point(0.5, 0.5)
    };
    value.put("center", center);
    for (k, field, default) in [
        ("startRadiusFraction", "startFraction", 0.),
        ("endRadiusFraction", "endFraction", 0.5),
    ] {
        value.put(
            field,
            number(c.args.field(k).map_or(Some(default), scalar)?),
        )
    }
    Some(())
}
fn angular(c: &Call<'_>, value: &mut F) -> Option<()> {
    let degrees = |name| {
        if c.tag(name) != Some("angle") {
            return None;
        }
        c.value(name).at("degrees").at("value").number()
    };
    let start = if c.args.has("angle") {
        degrees("angle")?
    } else if c.args.has("startAngle") {
        degrees("startAngle")?
    } else {
        0.
    };
    let end = if c.args.has("startAngle") || c.args.has("endAngle") {
        degrees("endAngle")?
    } else {
        start + 360.
    };
    value.put("center", unit_point(c.value("center"))?);
    value.put("startAngle", number(start));
    value.put("endAngle", number(end));
    Some(())
}
pub(super) fn build(recipe: Recipe, c: &Call<'_>) -> Option<Answer> {
    let (mut value, source) = line(recipe, c)?;
    let kind = if matches!(recipe, Recipe::LinearGradient) {
        direction(
            &mut value,
            unit_point(c.value("startPoint"))?,
            unit_point(c.value("endPoint"))?,
        );
        "linearGradient"
    } else if matches!(recipe, Recipe::RadialGradient) {
        radial(c, &mut value)?;
        "radialGradient"
    } else if matches!(recipe, Recipe::EllipticalGradient) {
        elliptical(c, &mut value)?;
        "ellipticalGradient"
    } else if matches!(recipe, Recipe::AngularGradient) {
        angular(c, &mut value)?;
        "angularGradient"
    } else {
        "gradient"
    };
    Some(Answer::Gradient {
        kind,
        value,
        source,
    })
}

// Color.gradient, measured on 240 colors on macOS 26.5 and Mac Catalyst.
// Dark colors start lighter. Light colors end darker. The mixed end has
// 1.2 times the chroma about its own sRGB luminance.
pub(super) fn own(base: [u8; 4]) -> Option<Answer> {
    let [r, g, b, a] = base;
    let rgb = [r, g, b].map(|x| f64::from(x) / 255.);
    let luminance = |[r, g, b]: [f64; 3]| r * 0.2126 + g * 0.7152 + b * 0.0722;
    let l = luminance(rgb);
    let white = if l <= 0.25 {
        Some(0.2)
    } else if l <= 0.5 {
        Some(0.25)
    } else if l <= 0.75 {
        Some(0.3)
    } else {
        None
    };
    let mixed = rgb.map(|n| white.map_or(0.9 * n, |w| n + (1. - n) * w));
    let gray = luminance(mixed);
    let [r, g, b] = mixed.map(|n| ((gray + 1.2 * (n - gray)).clamp(0., 1.) * 255.).round() as u8);
    let other = rgba([r, g, b, a]);
    let own = rgba(base);
    let (colors, at) = if white.is_some() {
        (vec![other, own.clone(), own], 0.7)
    } else {
        (vec![own.clone(), own, other], 1. - 0.7)
    };
    let mut value = gradient(F::List(colors), numbers([0., at, 1.]))?;
    direction(&mut value, point(0.5, 0.), point(0.5, 1.));
    Some(typed("linearGradient", value))
}
