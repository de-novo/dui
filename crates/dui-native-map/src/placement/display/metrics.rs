//! Physical display observations and density-dependent Compose values.
use super::*;

fn measured_dp(value: f64) -> F {
    obj([("value", quantity(value)), ("unit", text("dp"))])
}

pub(super) fn points(pixels: &F, scale: f64) -> Result<F> {
    if !pixels.is_object() {
        return Ok(quantity(coerced(pixels)? / scale));
    }
    let mut out = obj([]);
    for (k, value) in pixels.pairs() {
        out.put(k, points(value, scale)?);
    }
    Ok(out)
}

// Select edges before reading their measurements. An invalid length on
// an unrelated side must not turn an otherwise valid inset into a gap.
pub(super) fn insets(v: &F) -> Result<F> {
    let mut sides = vec![];
    for edge in v.at("edges").items() {
        match edge.text() {
            Some("horizontal") => sides.extend([text("left"), text("right")]),
            Some("vertical") => sides.extend([text("top"), text("bottom")]),
            Some("top" | "bottom") => sides.push(edge.clone()),
            Some("start") => sides.push(text(if v.string("direction") == Some("rtl") {
                "right"
            } else {
                "left"
            })),
            _ => return Err("Unknown inset edge".into()),
        }
    }
    let Some(values) = v.field("values") else {
        return Ok(F::List(sides));
    };
    let mut result = obj([]);
    for side in sides {
        let edge = side.text().ok_or("Missing inset edge")?;
        let mut widest = f64::NEG_INFINITY;
        for value in values.at(edge).items() {
            widest = widest.max(number(value, "an inset")?);
        }
        result.put(edge, measured_dp(widest));
    }
    Ok(result)
}

pub(super) fn hairline(v: &F) -> Result<F> {
    if !v.at("lines").items().contains(v.at("path")) {
        return Ok(dp(0.));
    }
    let Some(density) = v.field("density") else {
        return Ok(obj([("needDensity", F::Bool(true))]));
    };
    Ok(measured_dp(1. / coerced(density)?))
}

pub(super) fn shift(v: &F) -> Result<F> {
    let share = number(v.at("share"), "multiplier")?;
    let ratio = coerced(v.at("density"))?;
    let ascent = number(v.at("ascent"), "ascent")?;
    Ok(measured_dp(-(-ascent * ratio * share).ceil() / ratio))
}

pub(super) fn axis(v: &F) -> Result<F> {
    let rule = v.at("rule");
    let columns = path(v, "columns")?.contains(path(rule, "name")?);
    let (axis, gap, ends) = if columns {
        (
            "width",
            "horizontalArrangement.space",
            ["contentPadding.start", "contentPadding.end"],
        )
    } else {
        (
            "height",
            "verticalArrangement.space",
            ["contentPadding.top", "contentPadding.bottom"],
        )
    };
    Ok(obj([
        ("room", text(path(rule.at("room"), axis)?)),
        ("gap", text(gap)),
        ("ends", F::List(ends.map(text).into())),
    ]))
}

pub(super) fn cells(v: &F) -> Result<F> {
    let mut total = 0.;
    for x in v.at("ends").items() {
        total += number(x, "an inset")?;
    }
    let wide = number(v.at("room"), "room")? - total;
    let size = number(v.at("size"), "size")?;
    let gap = number(v.at("gap"), "an inset")?;
    let count = ((wide + gap) / (size + gap)).floor();
    let count = if count < 1. { 1. } else { count };
    if v.string("name") == Some("Adaptive") {
        return Ok(obj([("cells", text("Fixed")), ("count", quantity(count))]));
    }
    // Send a single repeated size. The host materializes the array and
    // retains its native RangeError for an invalid length.
    Ok(obj([
        ("cells", text("Sizes")),
        ("count", quantity(count)),
        ("item", measured_dp(size.min(wide))),
    ]))
}
