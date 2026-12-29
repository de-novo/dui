//! Animator sets share one clock walker between navigation and vector targets.
use super::*;
use crate::drawing::path::parse;
use std::collections::BTreeSet;

fn scalar(v: &F) -> Option<f64> {
    if let Some(x) = v.number() {
        return Some(x);
    }
    if let F::Bool(b) = v {
        return Some(if *b { 1. } else { 0. });
    }
    if let Some(s) = v.text() {
        let s = s.trim();
        if s.is_empty() {
            return Some(0.);
        }
        return s.parse::<f64>().ok().filter(|x| x.is_finite());
    }
    if !exists(v) { Some(0.) } else { None }
}
fn detail(v: &F) -> String {
    if truth(v) && v.string("nonFinite") != Some("NaN") {
        label(v)
    } else {
        String::new()
    }
}
fn time(g: &F, k: &str, default: f64) -> f64 {
    g.field(k)
        .filter(|x| exists(x))
        .map_or(default, |v| match v.string("nonFinite") {
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            _ => scalar(v).unwrap_or(f64::NAN),
        })
}
fn length(node: &F) -> Read<f64> {
    let g = args(node);
    if name(node) == "set" {
        let seq = g.string("ordering") == Some("sequentially");
        let mut end = 0_f64;
        let mut start = 0.;
        for child in children(node) {
            let d = length(child)?;
            let finish = start + d;
            if finish.is_nan() {
                return Ok(finish);
            }
            end = end.max(finish);
            if seq {
                start = finish
            }
        }
        return Ok(end);
    }
    if g.at("repeatCount").number() == Some(-1.) {
        return Err(
            "An animator that repeats without end has no end that the next one starts at".into(),
        );
    }
    Ok(time(g, "startOffset", 0.) + time(g, "duration", 300.) * (time(g, "repeatCount", 0.) + 1.))
}
pub(super) fn visit<'a>(
    node: &'a F,
    offset: f64,
    vector: bool,
    emit: &mut impl FnMut(&'a F, f64) -> Read<()>,
) -> Read<()> {
    let g = args(node);
    if name(node) == "set" {
        let seq = g.string("ordering") == Some("sequentially");
        let mut start = 0.;
        let starts = children(node)
            .iter()
            .map(|c| {
                let at = start;
                if seq {
                    start += length(c)?
                }
                Ok((c, at))
            })
            .collect::<Read<Vec<_>>>()?;
        for (child, at) in starts {
            visit(child, offset + at, vector, emit)?
        }
        return Ok(());
    }
    if name(node) != "objectAnimator" {
        return Err(gap(
            if vector {
                "The animator of the target is not known"
            } else {
                "The animator is not known"
            },
            name(node),
        ));
    }
    if vector && !children(node).is_empty() {
        return Err("An animator with value holders or keyframes is not read yet".into());
    }
    if g.has("pathData") || g.has("propertyXName") {
        return Err(if vector {
            "An animator along a path of an animated vector is not read"
        } else {
            "An animator along a path of a navigation is not read"
        }
        .into());
    }
    emit(g, offset + time(g, "startOffset", 0.))
}
fn morph(a: &F, b: &F) -> Read<()> {
    let mismatch = || {
        gap(
            "The path data of the animator cannot morph: Android refuses the drawable",
            &format!("{} → {}", label(a), label(b)),
        )
    };
    let [from, to] = [a, b].map(|v| parse(v.text().unwrap_or_default()));
    let (Ok(from), Ok(to)) = (from, to) else {
        return Err(mismatch());
    };
    if from.len() != to.len() || from.iter().zip(&to).any(|(x, y)| x.op != y.op) {
        return Err(mismatch());
    }
    for (x, y) in from.iter().zip(&to) {
        if x.op.to_lowercase().contains("arc")
            && serde_json::to_vec(x).ok() != serde_json::to_vec(y).ok()
        {
            return Err("An arc of a morphing path blends by its own numbers in Android, which the model's segments do not".into());
        }
    }
    Ok(())
}
fn color(v: &F) -> Read<F> {
    if v.items().len() == 4 {
        return Ok(v.clone());
    }
    let c = prepare::Action::Color.read(v)?;
    if exists(&c) {
        Ok(c)
    } else {
        Err(gap("The color of the animator is not known", &detail(v)))
    }
}
fn values(g: &F, source: &F, map: &F, key: &str, earlier: bool) -> Read<(F, bool)> {
    let ty = g
        .string("valueType")
        .filter(|s| !s.is_empty())
        .or(map.string("inferred"));
    let to = g
        .field("valueTo")
        .ok_or("An animator without valueTo is not read")?;
    let from = if let Some(v) = g.field("valueFrom") {
        v
    } else {
        if earlier {
            return Err("An animator without valueFrom starts where another animator of the set left the value".into());
        }
        let reason = "An animator without valueFrom starts from the node's own value, which the fact does not give";
        source
            .at("values")
            .field(key)
            .filter(|v| exists(v))
            .or(map.field("initial"))
            .ok_or_else(|| gap(reason, key))?
    };
    let (a, b) = match ty {
        Some("colorType") => (color(from)?, color(to)?),
        Some("pathType") => {
            morph(from, to)?;
            (from.clone(), to.clone())
        }
        _ => {
            let bad = || {
                let v = if exists(g.at("valueFrom")) {
                    g.at("valueFrom")
                } else {
                    to
                };
                gap("The value of the animator is not known", &detail(v))
            };
            let a = if g.has("valueFrom") {
                scalar(from)
            } else {
                from.number()
            };
            (n(a.ok_or_else(bad)?), n(scalar(to).ok_or_else(bad)?))
        }
    };
    Ok((obj([("from", a), ("to", b)]), ty == Some("colorType")))
}
fn interpolator(f: &F, g: &F) -> Read<Option<F>> {
    let Some(s) = g.string("interpolator") else {
        return Ok(g.field("interpolator").cloned());
    };
    let Some(key) = [
        "@android:interpolator/",
        "@android:anim/",
        "@interpolator/",
        "@anim/",
    ]
    .iter()
    .find_map(|p| s.strip_prefix(p))
    .filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) else {
        return Ok(Some(text(s)));
    };
    if s.starts_with("@android:")
        && super::super::rule(f.string("platform").unwrap_or("Android"), "curves", key)?.is_some()
    {
        return Ok(Some(text(key)));
    }
    Ok(Some(
        need(
            f.at("resources"),
            key,
            &gap("The interpolator is a resource of the application", s),
        )?
        .clone(),
    ))
}
pub(super) fn leaves(f: &F) -> Read<F> {
    if !matches!(f.at("targets"), F::List(_)) || !f.at("nodes").is_object() {
        return Err(gap("vectorNodes", ""));
    }
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for (i, target) in f.at("targets").items().iter().enumerate() {
        let id = target.string("name").unwrap_or_default();
        let node = need(
            f.at("nodes"),
            id,
            &gap("The target names no node of the vector", id),
        )?;
        let mut input = obj([("node", text(name(node)))]);
        prepare::Action::VectorInput.read(&input)?;
        let mut rows = vec![];
        visit(target.at("animation"), 0., true, &mut |g, start| {
            rows.push((g, start));
            Ok(())
        })?;
        for (g, start) in rows {
            let key = g.string("propertyName").unwrap_or("undefined");
            input.put("key", text(key));
            let sample = g
                .field("valueFrom")
                .filter(|v| exists(v))
                .or(g.field("valueTo"));
            input.assign("sample", sample);
            let map = prepare::Action::VectorInput.read(&input)?;
            let (ends, color) = values(g, node, &map, key, !seen.insert(format!("{id}.{key}")))?;
            let mut times = obj([]);
            for k in ["duration", "repeatCount"] {
                if let Some(v) = g.field(k) {
                    times.put(k, scalar(v).map(n).unwrap_or_else(|| v.clone()))
                }
            }
            times.assign("repeatMode", g.field("repeatMode"));
            times.assign("interpolator", interpolator(f, g)?.as_ref());
            // An unbounded preceding child keeps an infinite offset. JSON
            // null would instead mean an unknown value to the timing reader.
            times.put(
                "startOffset",
                if start.is_finite() {
                    n(start)
                } else {
                    obj([("nonFinite", text(&js_text(start)))])
                },
            );
            let mut call = obj([
                ("input", map.at("input").clone()),
                ("values", ends),
                (
                    "spec",
                    obj([("type", text("objectAnimator")), ("arguments", times)]),
                ),
            ]);
            if map
                .string("input")
                .is_some_and(|s| s.starts_with("translation"))
            {
                call.put("unit", text("px"))
            }
            out.push(obj([
                ("target", n(i as f64)),
                ("key", text(key)),
                ("color", F::Bool(color)),
                ("call", call),
            ]))
        }
    }
    Ok(F::List(out))
}
