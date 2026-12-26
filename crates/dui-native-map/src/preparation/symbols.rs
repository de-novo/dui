//! UIKit applies a later point size over an earlier style. An explicit
//! weight wins over a style weight, including after a removal.
use super::*;
use crate::foundation::color::color;

fn reference(key: &str) -> F {
    F::object([("source", text(key))])
}
fn put(out: &mut F, part: &F) {
    if part.has("pointSize") {
        out.assign("styleWeight", None);
    }
    merge(out, part);
}

fn colors(v: &F, out: &mut F) -> Option<()> {
    if v.has("hierarchicalColor") {
        out.put("mode", F::object([("value", text("hierarchical"))]));
        out.put("primary", reference("hierarchicalColor"));
    }
    if let Some(palette) = v.field("paletteColors") {
        let list = palette.at("value").items();
        if !(1..=3).contains(&list.len()) {
            return None;
        }
        out.put("mode", F::object([("value", text("palette"))]));
        for (i, item) in list.iter().enumerate() {
            color(item)?;
            out.put(
                ["primary", "secondary", "tertiary"][i],
                F::object([("palette", index(i)?)]),
            );
        }
    }
    if v.has("mode") {
        out.put("mode", reference("mode"));
    }
    Some(())
}

pub(super) fn configuration(v: &F) -> Option<F> {
    let args = v.at("args");
    let mut out = F::object([]);
    for key in ["self", "other"] {
        if let Some(arg) = args.field(key) {
            if !flag(v, key) {
                return None;
            }
            let mut part = F::object([]);
            for (k, _) in arg.at("value").pairs() {
                part.put(k, F::object([("base", text(key)), ("member", text(k))]));
            }
            put(&mut out, &part);
        }
    }
    let mut rest = F::object([]);
    for (key, _) in args.pairs() {
        if !matches!(
            key.as_str(),
            "self"
                | "other"
                | "font"
                | "textStyle"
                | "hierarchicalColor"
                | "paletteColors"
                | "mode"
                | "weight"
                | "without"
        ) {
            rest.put(key, reference(key));
        }
    }
    put(&mut out, &rest);
    if !matches!(args.at("weight").at("value"), F::Null)
        && args.at("weight").string("value") != Some("unspecified")
    {
        out.put("ownWeight", reference("weight"));
    }
    if args.has("font") || args.has("textStyle") {
        let font = v.field("font")?;
        let weight = if font.has("weight") {
            F::object([("font", text("weight"))])
        } else {
            F::object([("value", text("regular"))])
        };
        out.assign("styleWeight", None);
        out.put("pointSize", F::object([("font", text("size"))]));
        out.put(
            if args.has("font") {
                "ownWeight"
            } else {
                "styleWeight"
            },
            weight,
        );
    }
    colors(args, &mut out)?;
    out.assign("weight", None);
    match args.at("without").string("value") {
        Some("textStyle") => out.assign("styleWeight", None),
        Some("scale") => out.assign("scale", None),
        Some("weight") => out.assign("ownWeight", None),
        Some("pointSizeAndWeight") => {
            out.assign("ownWeight", None);
            if !out.has("styleWeight") {
                out.assign("pointSize", None);
            }
        }
        Some(_) => return None,
        None => {}
    }
    if let Some(weight) = out
        .field("ownWeight")
        .or_else(|| out.field("styleWeight"))
        .cloned()
    {
        out.put("weight", weight);
    }
    Some(out)
}
