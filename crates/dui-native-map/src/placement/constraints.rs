//! Each input constraint can stay on its view or produce a list for each
//! named child. Plans carry positions so the host retains the source fact.
use super::*;
mod bindings;
pub(super) use bindings::{model_names, settings};

fn list_path(fact: &F) -> F {
    text(if fact.string("platform") == Some("macOS") {
        "AppKit.NSView.constraints"
    } else {
        "UIKit.UIView.constraints"
    })
}
fn single(fact: &F) -> F {
    obj([
        ("api", fact.at("path").clone()),
        ("args", fact.at("value").clone()),
    ])
}
fn dimension(fact: &F, all: &[F]) -> F {
    let v = fact.at("value");
    if !yes(fact, "length") || !v.is_object() {
        return F::Null;
    }
    let inset = all.iter().any(|other| {
        yes(other, "insets")
            && other.field("platform") == fact.field("platform")
            && other.field("on") == fact.field("on")
            && (!other.has("state") || other.field("state") == fact.field("state"))
    });
    if inset || v.has("priority") || v.has("isActive") {
        return list_path(fact);
    }
    let side = v.at("self");
    let side = side
        .field("value")
        .filter(|x| **x != F::Null)
        .unwrap_or(side);
    if side.string("item") != Some("self")
        || side.string("guide").is_some_and(|k| !k.is_empty())
        || yes(side, "guide")
        || side.at("guide").is_object()
    {
        return F::Null;
    }
    F::Bool(true)
}
pub(super) fn dimensions(v: &F) -> F {
    F::List(v.items().iter().map(|f| dimension(f, v.items())).collect())
}

fn names(v: &F, id: &str) -> bool {
    v.text() == Some(id)
        || v.items().iter().any(|x| names(x, id))
        || v.pairs().iter().any(|(_, x)| names(x, id))
}
fn seen(v: &F, id: &str) -> F {
    match v {
        F::Text(s) if s == "self" => text("superview"),
        F::Text(s) if s == id => text("self"),
        F::List(items) => F::List(items.iter().map(|x| seen(x, id)).collect()),
        F::Record(entries) => F::Record(
            entries
                .iter()
                .map(|(key, x)| (key.clone(), seen(x, id)))
                .collect(),
        ),
        F::Text(_) | F::Number(_) | F::Null | F::Bool(_) => v.clone(),
    }
}
fn deal(fact: &F, ids: &[F]) -> Option<F> {
    let v = fact.at("value");
    let part = fact.string("part")?;
    let named: Vec<_> = ids
        .iter()
        .enumerate()
        .filter_map(|(i, x)| {
            let id = format!("#{}", x.text()?);
            names(v, &id).then_some((i, id))
        })
        .collect();
    if named.is_empty() {
        return None;
    }
    let list = matches!(part, "list" | "near" | "away");
    let mut key = None;
    let items = if !list {
        vec![single(fact)]
    } else if matches!(v, F::List(_)) {
        v.items().to_vec()
    } else {
        let (k, entry) = v
            .pairs()
            .iter()
            .find(|(_, e)| matches!(e.at("value"), F::List(_) | F::Record(_)))?;
        if k.is_empty() {
            return None;
        }
        key = Some(k.as_str());
        if let F::List(xs) = entry.at("value") {
            xs.clone()
        } else {
            vec![entry.at("value").clone()]
        }
    };
    let holding = |xs: Vec<F>| {
        let mut value = F::List(xs);
        if let Some(k) = key {
            let mut wrapper = v.at(k).clone();
            wrapper.put("value", value);
            value = v.clone();
            value.put(k, wrapper);
        }
        let mut edit = obj([("value", value)]);
        if !list {
            edit.put("path", list_path(fact));
        }
        edit
    };
    let own: Vec<_> = items
        .iter()
        .filter(|x| !named.iter().any(|(_, id)| names(x, id)))
        .cloned()
        .collect();
    let kept = if part == "format" || own.is_empty() {
        F::Null
    } else {
        holding(own)
    };
    let mut handed = vec![];
    for (i, id) in named {
        let edit = if part == "format" {
            obj([("value", seen(v, &id))])
        } else {
            holding(
                items
                    .iter()
                    .filter(|x| names(x, &id))
                    .map(|x| seen(x, &id))
                    .collect(),
            )
        };
        handed.push(obj([("index", n(i as f64)), ("edit", edit)]));
    }
    Some(obj([("kept", kept), ("handed", F::List(handed))]))
}
pub(super) fn distribute(v: &F) -> F {
    let ids = v.at("ids").items();
    F::List(
        v.at("facts")
            .items()
            .iter()
            .map(|f| deal(f, ids).unwrap_or(F::Null))
            .collect(),
    )
}
