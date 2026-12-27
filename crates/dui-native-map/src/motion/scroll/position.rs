//! The Apple scroll rules name the supported edge, reveal and snap values.
//! Only the modifier's anchor affects a target. Its ID stays on the host.
use super::{F, last, number, pair, text};

fn declares(pairs: Vec<F>) -> F {
    F::object([("declares", F::List(pairs))])
}

fn offsets(point: &F, inset: &F) -> Option<F> {
    let mut result = vec![];
    for (axis, side, property) in [
        ("x", "left", "initialScrollOffsetX"),
        ("y", "top", "initialScrollOffsetY"),
    ] {
        let Some(amount) = point.field(axis) else {
            continue;
        };
        let before = match inset.field(side) {
            None => 0.,
            Some(edge) => edge.field("value").unwrap_or(edge).number()?,
        };
        let value = amount.number()? + before;
        if !value.is_finite() || value < 0. {
            return None;
        }
        result.push(pair(
            property,
            F::object([
                ("kind", text("length")),
                ("value", number(value)),
                ("unit", text("px")),
            ]),
        ));
    }
    (!result.is_empty()).then(|| declares(result))
}

fn target(v: &F, source: &str) -> Option<F> {
    let rule = v.at("rule");
    let pairs = if !v.has("anchor") {
        rule.at("reveal")
            .pairs()
            .iter()
            .map(|(k, value)| pair(k, value.clone()))
            .collect()
    } else {
        let align = rule.at("anchors").field(last(v.at("anchor"))?)?;
        vec![
            pair("initialScrollTarget", text("nearest")),
            pair("scrollSnapAlign", align.clone()),
        ]
    };
    Some(F::object([
        ("target", text(source)),
        ("declares", F::List(pairs)),
    ]))
}

pub(super) fn plan(v: &F) -> Option<F> {
    if let Some(position) = v.field("position") {
        for name in position.at("names").items() {
            if !matches!(
                name.text()?,
                "idType" | "id" | "anchor" | "edge" | "point" | "x" | "y"
            ) {
                return None;
            }
        }
        if position.at("id") == &F::Bool(true) {
            return target(v, "position");
        }
        if position.has("edge") {
            let edge = v.at("rule").at("edges").field(last(position.at("edge"))?)?;
            return Some(declares(vec![pair("initialScrollPosition", edge.clone())]));
        }
        if let Some(point) = position.field("point") {
            return offsets(point, &F::Null);
        }
        if position.has("x") || position.has("y") {
            return offsets(position, &F::Null);
        }
    } else if let Some(point) = v.field("held").or_else(|| v.field("offset")) {
        return offsets(point, v.at("inset"));
    } else if v.at("id") == &F::Bool(true) {
        return target(v, "id");
    }
    Some(declares(vec![]))
}
