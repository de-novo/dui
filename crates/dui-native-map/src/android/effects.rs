//! Android uses a radius-to-sigma conversion. Shadows need twice the
//! sigma, whereas a blur filter records the sigma itself.
use super::*;
use crate::foundation::number::four_decimals;

fn sigma(radius: f64) -> f64 {
    if radius > 0. {
        radius * 0.57735 + 0.5
    } else {
        0.
    }
}

pub(super) fn shadow(v: &F, o: &F, offset: Option<&F>) -> Option<String> {
    let dp = |arg: Option<&F>| match arg {
        None => Some(0.),
        Some(v) if v.string("unit") == Some("dp") => v.at("value").number(),
        Some(_) => None,
    };
    let radius = dp(Some(v.at("radius")))?;
    if radius < 0. || v.at("alpha").has("unit") {
        return None;
    }
    let alpha = v
        .field("alpha")
        .map_or(Some(1.), |a| a.at("value").number())?;
    if !(0.0..=1.).contains(&alpha) {
        return None;
    }
    if let Some(blend) = v.field("blendMode").filter(|b| **b != F::Null)
        && blend.string("value") != Some("SrcOver")
    {
        return None;
    }
    let mut rgba = byte_color(v.at("color").at("value"))?;
    rgba[3] = (f64::from(rgba[3]) * alpha).round() as u8;
    let pos = offset.unwrap_or(v);
    let lengths = [
        dp(pos.field("x"))?,
        dp(pos.field("y"))?,
        2. * sigma(radius),
        dp(v.field("spread"))?,
    ];
    let values = lengths
        .map(|x| format!("{}px", js_text(four_decimals(x))))
        .join(" ");
    let prefix = if yes(o, "inset") { "inset " } else { "" };
    Some(format!("{prefix}{values} {}", hex(rgba)))
}

pub(super) fn shadows(v: &F, o: &F) -> Option<F> {
    if *v == F::Null {
        return skip();
    }
    let mut values = vec![];
    for item in list(v).iter().rev() {
        only(
            item,
            &["radius", "spread", "offset", "color", "alpha", "blendMode"],
        )?;
        let pos = item.field("offset").map(inner);
        if let Some(p) = pos {
            only(p, &["x", "y"])?
        }
        values.push(shadow(item, o, pos)?)
    }
    Some(if values.is_empty() {
        keyword("none")
    } else {
        keyword(values.join(", "))
    })
}

pub(super) fn blur(v: &F, unit: Option<&str>, backdrop: bool) -> Option<F> {
    let (radius, u) = if let Some(u) = unit {
        (nonnegative(v)?, allowed(u, SCREEN)?)
    } else {
        if backdrop && only(v, &["sigma"]).is_some() {
            let (s, u) = dim(v.at("sigma"), SCREEN)?;
            return Some(length(round(s), u));
        }
        if *v == F::Null || v.has("type") || !backdrop && v.has("offset") {
            return skip();
        }
        only(v, &["x", "y", "edge"])?;
        if !backdrop && word(v, "edge", "Decal")? != "Decal" {
            return None;
        }
        let (x, y) = (v.at("x"), v.at("y"));
        if x.at("value") != y.at("value") || x.at("unit") != y.at("unit") {
            return None;
        }
        (
            nonnegative(x.at("value"))?,
            allowed(x.string("unit")?, SCREEN)?,
        )
    };
    let s = round(sigma(radius));
    if backdrop {
        return Some(length(s, u));
    }
    Some(operations(
        "filters",
        vec![obj([("kind", text("blur")), ("radius", size(s, u))])],
    ))
}

fn tint(v: &F, o: &F) -> Option<F> {
    only(v, &["filter", "color", "blendMode"])?;
    let color = color(v.at("color"))?;
    let mode = match word(v, "blendMode", "SrcIn")? {
        "SrcIn" => "source-in",
        "SrcAtop" => "source-atop",
        "SrcOver" => "source-over",
        "Modulate" => "multiply",
        "Screen" => "screen",
        "Plus" => "plus",
        _ => return None,
    };
    Some(if o.string("aspect") == Some("mode") {
        keyword(mode)
    } else {
        color
    })
}

pub(super) fn filter(v: &F, o: &F, is_tint: bool) -> Option<F> {
    if *v == F::Null {
        return skip();
    }
    let op = match v.string("filter")? {
        "tint" if is_tint => return tint(v, o),
        "tint" if yes(o, "tint") => return skip(),
        "matrix" => serde_json::from_value(crate::drawing::decoration::matrix(
            &v.at("values").to_json(),
        )?)
        .ok()?,
        "lighting" => {
            only(v, &["filter", "multiply", "add"])?;
            let [r, g, b, _] = byte_color(v.at("multiply"))?;
            if r != g || g != b || byte_color(v.at("add"))?[..3] != [0; 3] {
                return None;
            }
            obj([
                ("kind", text("brightness")),
                ("amount", n(round(f64::from(r) / 255.))),
            ])
        }
        _ => return None,
    };
    if is_tint {
        skip()
    } else {
        Some(operations("filters", vec![op]))
    }
}
