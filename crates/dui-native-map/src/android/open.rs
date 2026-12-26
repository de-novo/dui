//! Structured Android view values and Compose markers, offsets and blur ramps.
use super::*;

fn pixels(v: &F) -> Option<f64> {
    allowed(v.string("unit")?, UNITS)?;
    Some(round(v.at("value").number()?))
}
fn quoted(s: String) -> F {
    keyword(format!("\"{s}\""))
}

pub(super) fn sizes(v: &F) -> Option<F> {
    let mut sizes = v.items().iter().map(pixels).collect::<Option<Vec<_>>>()?;
    if sizes.is_empty() || sizes.iter().any(|x| *x <= 0.) {
        return None;
    }
    sizes.sort_by(f64::total_cmp);
    sizes.dedup();
    Some(quoted(
        sizes.into_iter().map(js_text).collect::<Vec<_>>().join(" "),
    ))
}

// Preserve the zero values admitted by the existing alpha range checks.
fn alpha_value(v: &F) -> Option<f64> {
    match v {
        F::Null | F::Bool(false) => Some(0.),
        F::Bool(true) => Some(1.),
        F::List(items) if items.is_empty() => Some(0.),
        F::Text(s) => s.trim().parse().ok(),
        F::Number(_) | F::List(_) | F::Record(_) => v.number(),
    }
}
pub(super) fn alpha(v: &F, o: &F, extra: &F) -> Option<F> {
    let base = o.at("base").number()?;
    let value = alpha_value(v)?;
    if *extra != F::Null || base <= 0. || !(0.0..=base).contains(&value) {
        return None;
    }
    Some(typed(
        "color",
        text(hex([0, 0, 0, (255. * value / base).round() as u8])),
    ))
}

pub(super) fn edges(v: &F, o: &F) -> Option<F> {
    let mut names = vec![];
    for item in list(v) {
        names.extend(item.text()?.split('|'))
    }
    if names == ["none"] {
        return Some(keyword("none"));
    }
    if names.is_empty() {
        return None;
    }
    let sides = ["top", "bottom", "start", "end"];
    let mut marks = [false; 4];
    let both = names.contains(&"left") && names.contains(&"right");
    for name in names {
        let index = if matches!(name, "left" | "right") {
            let rtl = match o.string("direction") {
                Some("rtl") => true,
                Some("ltr") => false,
                _ if both => false,
                _ => return None,
            };
            if (name == "left") != rtl { 2 } else { 3 }
        } else {
            sides.iter().position(|k| *k == name)?
        };
        marks[index] = true
    }
    Some(keyword(
        sides
            .into_iter()
            .zip(marks)
            .filter_map(|(k, seen)| seen.then_some(k))
            .collect::<Vec<_>>()
            .join(" "),
    ))
}

pub(super) fn shifted(v: &F, extra: &F) -> Option<F> {
    let F::Bool(enabled) = v else { return None };
    if *enabled && yes(extra, "value") {
        Some(keyword("ink-shifted"))
    } else {
        skip()
    }
}

pub(super) fn offset(v: &F, u: Option<&str>) -> Option<F> {
    let offset = v.at("offset");
    if u.is_some() || *offset == F::Null {
        return skip();
    }
    let axis = |k| Some(super::size(round(inner(offset.at(k)).number()?), "px"));
    Some(operations(
        "transforms",
        vec![obj([("translate", point(axis("x")?, axis("y")?))])],
    ))
}

fn place(v: &F) -> Option<String> {
    let value = inner(v);
    Some(format!(
        "{}px {}px",
        js_text(pixels(value.at("x"))?),
        js_text(pixels(value.at("y"))?)
    ))
}
fn head(v: &F) -> Option<String> {
    let kind = v.string("type")?;
    let fields = match kind {
        "linear" => match v.string("line") {
            Some("vertical") => "0 0 0 1".to_owned(),
            Some("horizontal") => "0 0 1 0".to_owned(),
            Some(_) => return None,
            None => format!("{} {}", place(v.at("start"))?, place(v.at("end"))?),
        },
        "radial" => {
            let center = if *v.at("center") == F::Null {
                "0.5 0.5".to_owned()
            } else {
                place(v.at("center"))?
            };
            let radius = if *v.at("radius") == F::Null {
                "auto".to_owned()
            } else {
                format!("{}px", js_text(pixels(v.at("radius")).filter(|x| *x > 0.)?))
            };
            format!("{center} {radius}")
        }
        _ => return None,
    };
    Some(format!("{kind} {fields}"))
}
pub(super) fn ramp(v: &F, u: Option<&str>, o: &F) -> Option<F> {
    if let Some(unit) = u {
        allowed(unit, UNITS)?;
    }
    if !v.has("type") {
        return skip();
    }
    let mut fields = vec![head(v)?];
    let mut stops = vec![];
    let values = inner(v.at("stops"));
    if *values == F::Null {
        stops.push((0., pixels(v.at("startRadius"))?));
        stops.push((1., pixels(v.at("endRadius"))?));
    } else {
        if !(2..=16).contains(&values.items().len()) {
            return None;
        }
        for stop in values.items() {
            stops.push((
                round(inner(stop.at("fraction")).number()?),
                pixels(stop.at("radius"))?,
            ))
        }
    }
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (at, radius) in stops {
        if radius < 0. {
            return None;
        }
        fields.push(format!("{} {}", js_text(at), js_text(round(radius / 2.))))
    }
    let prefix = if yes(o, "backdrop") { "backdrop " } else { "" };
    Some(quoted(format!("{prefix}{}", fields.join(", "))))
}

pub(super) fn bullet(v: &F) -> Option<F> {
    let shape = inner(v.at("shape"));
    let corners = shape.at("corners");
    let circle = shape.text() == Some("CircleShape")
        || shape.string("shape") == Some("RoundedCornerShape")
            && (corners.number() == Some(50.)
                || corners.pairs().iter().all(|(_, c)| {
                    c.string("unit") == Some("percent")
                        && c.at("value").number().is_some_and(|x| x >= 50.)
                }));
    let style = inner(v.at("drawStyle"));
    if !v.has("drawStyle") || style.text() == Some("Fill") {
        if circle {
            return Some(keyword("disc"));
        }
        return (shape.text() == Some("RectangleShape")).then(|| keyword("square"));
    }
    only(style, &["width"])?;
    (circle && pixels(style.at("width"))? == 1.).then(|| keyword("circle"))
}
pub(super) fn size(v: &F) -> Option<F> {
    let w = v.at("width");
    let h = v.at("height");
    allowed(w.string("unit")?, &["em", "sp"])?;
    nonnegative(w.at("value"))?;
    if w.at("unit") != h.at("unit") || w.at("value") != h.at("value") {
        return None;
    }
    Some(as_length(w))
}
fn as_length(w: &F) -> F {
    let mut result = obj([("kind", text("length"))]);
    for (k, v) in w.pairs() {
        result.put(k, v.clone())
    }
    result
}
pub(super) fn indent(v: &F) -> Option<F> {
    let u = allowed(v.at("indentation").string("unit")?, &["em", "sp"])?;
    let dimension = |k| {
        let item = v.at(k);
        (item.string("unit") == Some(u))
            .then(|| item.at("value").number())
            .flatten()
    };
    Some(length(
        dimension("indentation")?.max(dimension("width")? + dimension("padding")?),
        u,
    ))
}
pub(super) fn opacity(v: &F) -> Option<F> {
    if *v == F::Null {
        return skip();
    }
    (0.0..=1.)
        .contains(&alpha_value(v)?)
        .then(|| typed("number", v.clone()))
}
pub(super) fn stroke(v: &F, o: &F) -> Option<F> {
    only(v, &["width", "cap"])?;
    if pixels(v.at("width"))? == 0. {
        return None;
    }
    if o.string("aspect") == Some("width") {
        return Some(as_length(v.at("width")));
    }
    Some(keyword(match inner(v.at("cap")).text().unwrap_or("Butt") {
        "Butt" => "butt",
        "Round" => "round",
        "Square" => "square",
        _ => return None,
    }))
}
