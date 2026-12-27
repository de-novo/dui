//! Register grouped writes separately from inputs::AREA. The declaration
//! reader still chooses the source and joins the original host facts.
use super::{Action, F, obj, text, unit};
use crate::{
    android::layers,
    foundation::register::{GroupEntry, GroupKind, KindContext, Write},
    placement,
};

fn fact(entry: &GroupEntry<'_>) -> F {
    let mut fact = obj([]);
    fact.assign("value", entry.fact.value.as_ref());
    fact.assign("unit", unit(&entry.fact.unit).as_ref());
    fact
}

fn part(entry: &GroupEntry<'_>) -> Option<F> {
    Some(text(entry.rule.part.as_ref()?))
}

fn layer(entries: &[GroupEntry<'_>]) -> Option<F> {
    let members = entries
        .iter()
        .map(|entry| {
            let mut rule = obj([("part", part(entry)?)]);
            rule.assign("unit", entry.rule.rest.get("unit"));
            Some(obj([("fact", fact(entry)), ("rule", rule)]))
        })
        .collect::<Option<Vec<_>>>()?;
    layers::group(&F::List(members))
}

fn siblings(entries: &[GroupEntry<'_>], ctx: &KindContext<'_>) -> Option<F> {
    let rules = entries
        .iter()
        .map(|entry| {
            let value = entry.fact.value.as_ref()?;
            if !value.at("margins").is_object() {
                return None;
            }
            Some(obj([
                ("name", part(entry)?),
                ("id", value.field("id")?.clone()),
                ("margins", value.field("margins")?.clone()),
            ]))
        })
        .collect::<Option<Vec<_>>>()?;
    let mut input = obj([("rules", F::List(rules))]);
    for key in ["direction", "facts"] {
        input.assign(key, ctx.rule.rest.get(key));
    }
    Some(placement::Action::SiblingEdges.read(&input))
}

fn declaration(kind: &str, entries: &[GroupEntry<'_>]) -> Option<F> {
    let parts = entries
        .iter()
        .map(|entry| {
            let mut item = fact(entry);
            item.put("part", part(entry)?);
            Some(item)
        })
        .collect::<Option<Vec<_>>>()?;
    let result = Action::Group.read(&obj([
        ("kind", text(kind)),
        ("input", text(&entries.first()?.rule.input)),
        ("entries", F::List(parts)),
    ]))?;
    Some(F::List(vec![result.field("style")?.clone()]))
}

fn combine(kind: &str, entries: &[GroupEntry<'_>], ctx: &KindContext<'_>) -> Option<Vec<Write>> {
    let first = entries.first()?;
    for entry in entries {
        let rule = crate::inputs::declarations::defining_rule(&entry.fact.input())?;
        if entry.fact.problem.is_some()
            || rule.kind.as_deref() != Some(kind)
            || rule.input != entry.rule.input
            || rule.kind != entry.rule.kind
            || rule.part != entry.rule.part
            || rule.property != entry.rule.property
            || rule.rest.get("unit") != entry.rule.rest.get("unit")
        {
            return None;
        }
        // Unless the host has joined their sources, separate declarations
        // cannot supply one another's missing shadow fields.
        if kind == "androidShadow" && entry.fact.from != first.fact.from {
            return None;
        }
    }
    let result = match kind {
        "layerTransform" => layer(entries)?,
        "siblingEdges" => siblings(entries, ctx)?,
        _ => declaration(kind, entries)?,
    };
    let F::List(styles) = result else { return None };
    styles
        .iter()
        .map(|style| {
            Some(Write {
                property: serde_json::from_value(style.field("property")?.to_json()).ok()?,
                value: serde_json::from_value(style.field("value")?.to_json()).ok()?,
            })
        })
        .collect()
}

macro_rules! groups {
    ($($name:literal => $reason:expr,)*) => {
        &[$(GroupKind { name: $name, unresolved: $reason, combine: |entries, ctx| combine($name, entries, ctx) },)*]
    };
}
const TRANSFORM: &str = "Native transform parts are invalid or compose in an undocumented order";
pub(super) const GROUPS: &[GroupKind] = groups! {
    "androidShadow" => "Incomplete, ambiguous or invalid native text shadow",
    "viewTransform" => TRANSFORM,
    "layerTransform" => TRANSFORM,
    "siblingEdges" => "The other child of the layout, or a margin, is not known",
};
