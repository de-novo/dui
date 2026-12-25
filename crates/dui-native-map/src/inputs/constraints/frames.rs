//! A frame is the initial geometry for an autoresizing mask or for
//! Core Animation constraints. A view constraint takes precedence over both.
use super::{
    ElementInputs, field, js_text, keyword, list, moves, named, number, plain, plus, scale, table,
    tidy,
};
use crate::inputs::INPUTS;
use serde_json::{Value as V, json};

fn data() -> Option<&'static V> {
    Some(&table()?["frames"])
}

fn points<const N: usize>(v: &V, keys: [&str; N]) -> Option<[f64; N]> {
    let mut out = [0.; N];
    for (slot, key) in out.iter_mut().zip(keys) {
        *slot = field(plain(v), key).as_f64()?;
    }
    Some(out)
}

fn frame(ctx: &ElementInputs) -> Option<[f64; 4]> {
    points(
        &ctx.siblings.get("frame")?["value"],
        ["x", "y", "width", "height"],
    )
}

fn equation(attribute: &str, terms: &[(&str, f64)], n: f64) -> String {
    let mut rhs = String::new();
    for &(operand, by) in terms {
        if tidy(by) == 0. {
            continue;
        }
        if rhs.is_empty() {
            rhs = scale(operand.into(), by);
        } else {
            rhs.push_str(if by < 0. { " - " } else { " + " });
            rhs.push_str(&scale(operand.into(), by.abs()));
        }
    }
    let n = tidy(n);
    let value = if rhs.is_empty() {
        js_text(n)
    } else {
        plus(rhs, n)
    };
    format!("{attribute} = {value}")
}

fn axis(start: f64, size: f64, total: f64, changes: [bool; 3]) -> Option<[(f64, f64); 2]> {
    let mut parts = [start, size, total - start - size];
    for (n, moves) in parts.iter_mut().zip(changes) {
        if !moves {
            *n = 0.;
        }
    }
    let moving = parts.iter().sum::<f64>();
    // A shortened view at the very start jumps to the far edge when both
    // margins resize. A proportional rule cannot describe that jump.
    if changes == [true, false, true] && start == 0. && moving != 0. {
        return None;
    }
    let count = changes.iter().filter(|b| **b).count() as f64;
    let share = |i: usize, length: f64| {
        let factor = if moving != 0. {
            parts[i] / moving
        } else if changes[i] {
            1. / count
        } else {
            0.
        };
        (factor, length - total * factor)
    };
    Some([share(0, start), share(1, size)])
}

fn resized(v: &V, o: &V, ctx: &ElementInputs) -> Option<Vec<String>> {
    let parts = &data()?["mask"];
    let mask = if v.is_null() {
        vec![]
    } else {
        list(v).iter().map(plain).collect::<Vec<_>>()
    };
    let mut vertical = false;
    for name in &mask {
        let mut known = false;
        for (key, sets) in parts.as_object()? {
            for names in sets.as_array()? {
                if names.as_array()?.contains(name) {
                    known = true;
                    vertical |= key != "x";
                }
            }
        }
        if !known {
            return None;
        }
    }
    let up = o["yAxis"] == "up";
    if vertical && !up && o["yAxis"] != "down" {
        return None;
    }
    let may = |key: &str| {
        let mut result = [false; 3];
        for (set, out) in parts[key].as_array()?.iter().zip(&mut result) {
            *out = set.as_array()?.iter().any(|name| mask.contains(&name));
        }
        Some(result)
    };
    let [x, y, w, h] = frame(ctx)?;
    let [width, height] = points(&o["container"], ["width", "height"])?;
    let top = if up { height - y - h } else { y };
    let [left, w] = axis(x, w, width, may("x")?)?;
    let [top, h] = axis(top, h, height, may(if up { "up" } else { "down" })?)?;
    let line = |attr, key, (factor, n)| equation(attr, &[(key, factor)], n);
    Some(vec![
        line("left", "parent.width", left),
        line("width", "parent.width", w),
        line("top", "parent.height", top),
        line("height", "parent.height", h),
    ])
}

struct LayerRule {
    vertical: bool,
    size: bool,
    text: String,
}

fn layer_rule(v: &V, up: bool) -> Option<LayerRule> {
    let v = plain(v);
    let item = match field(v, "sourceName").as_str()? {
        "superlayer" => "parent",
        s if named(s) => s,
        _ => return None,
    };
    let attribute = |key: &str| {
        let pair = &data()?["attributes"][field(v, key).as_str()?];
        let vertical = pair[0] == "y";
        let raw = pair[1].as_str()?;
        let turn = up && vertical && raw != "height";
        let name = match raw {
            "top" if turn => "bottom",
            "bottom" if turn => "top",
            name => name,
        };
        Some((vertical, name, turn))
    };
    let (vertical, name, turn) = attribute("attribute")?;
    let (_, source, invert) = attribute("sourceAttribute")?;
    // With an upward axis a position is parent.height minus its coordinate.
    let sign = if turn { -1. } else { 1. };
    let by = sign * number(v, "scale", 1.)?;
    let height = f64::from(u8::from(turn)) + if invert { by } else { 0. };
    let operand = format!("{item}.{source}");
    let terms = [
        (operand.as_str(), if invert { -by } else { by }),
        ("parent.height", height),
    ];
    Some(LayerRule {
        vertical,
        size: matches!(name, "width" | "height"),
        text: equation(name, &terms, sign * number(v, "offset", 0.)?),
    })
}

fn layers(v: &V, o: &V, ctx: &ElementInputs) -> Option<Vec<String>> {
    let up = o["yAxis"] == "up";
    let rules = plain(v)
        .as_array()?
        .iter()
        .map(|v| layer_rule(v, up))
        .collect::<Option<Vec<_>>>()?;
    let [x, y, w, h] = frame(ctx).unwrap_or([0.; 4]);
    if rules.is_empty()
        || !up && o["yAxis"] != "down" && (y != 0. || rules.iter().any(|r| r.vertical))
    {
        return None;
    }
    let mut out = rules.iter().map(|r| r.text.clone()).collect::<Vec<_>>();
    for (vertical, attr, start, size, length) in [
        (false, "left", x, "width", w),
        (true, "top", y, "height", h),
    ] {
        let own = rules.iter().filter(|r| r.vertical == vertical);
        let places = own.clone().filter(|r| !r.size).count();
        if places == 0 {
            out.push(if up && vertical {
                equation("bottom", &[("parent.height", 1.)], -start)
            } else {
                equation(attr, &[], start)
            });
        }
        if places < 2 && !own.clone().any(|r| r.size) {
            out.push(equation(size, &[], length));
        }
    }
    Some(out)
}

pub(crate) fn read(kind: &str, v: &V, o: &V, ctx: &ElementInputs) -> Option<V> {
    let lines = if kind == "autoresizing" {
        resized(v, o, ctx)?
    } else {
        layers(v, o, ctx)?
    };
    Some(keyword(format!("\"{}\"", lines.join(", "))))
}

pub(crate) fn placed(ctx: &ElementInputs) -> bool {
    let Ok(db) = INPUTS.as_ref() else {
        return false;
    };
    for (key, fact) in &ctx.siblings {
        if let Some(rule) = db.registry.rule(key)
            && rule.kind.as_deref() == Some("viewConstraints")
            && moves(
                fact,
                &json!({"part":rule.part,"spacing":rule.rest.get("spacing")}),
            )
        {
            return true;
        }
    }
    for (key, kind) in [("mask", "autoresizing"), ("layer", "layerConstraints")] {
        if let Some(f) = ctx.siblings.get(key) {
            let mut options = f.clone();
            if f["platform"] == "iOS" {
                options["yAxis"] = json!("down");
            }
            if read(kind, &f["value"], &options, ctx).is_some() {
                return true;
            }
        }
    }
    false
}

pub fn inputs() -> Option<V> {
    let mut all = data()?["inputs"].clone();
    for rule in INPUTS.as_ref().ok()?.registry.of_kind("viewConstraints") {
        all[&rule.input] = json!(rule.input);
    }
    Some(
        json!({"layerFrame":all,"layerConstraints":{"frame":all["frame"]},"autoresizing":{"frame":all["frame"]}}),
    )
}
