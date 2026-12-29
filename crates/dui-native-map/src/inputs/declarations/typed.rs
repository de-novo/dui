//! Typed entry points for the same declarations the source readers submit.
use super::{F, catalog, groups, projection, shadows, values};
use crate::{
    foundation::{
        reason::Reason,
        register::{Area, Converted, GroupEntry, GroupKind, KindContext, ValueKind, Write},
    },
    inputs::register::unit,
};

fn convert(kind: &str, value: Option<&F>, context: &KindContext<'_>) -> Converted {
    if context
        .rule
        .kind
        .as_deref()
        .is_some_and(|declared| declared != kind)
    {
        return Converted::Unconverted(Reason::UnresolvedValue);
    }
    let unit = unit(context.unit);
    value
        .and_then(|v| values::read(kind, v, unit.as_ref().and_then(F::text)))
        .and_then(|v| serde_json::from_value(v.to_json()).ok())
        .map_or(
            Converted::Unconverted(Reason::UnresolvedValue),
            Converted::Value,
        )
}

fn combine(
    kind: &str,
    entries: &[GroupEntry<'_>],
    context: &KindContext<'_>,
) -> Option<Vec<Write>> {
    let first = entries.first()?;
    let property = context.rule.property.as_deref()?;
    if context.rule.kind.as_deref()? != kind {
        return None;
    }
    let mut parts = Vec::with_capacity(entries.len());
    for entry in entries {
        let fact = entry.fact;
        let rule = catalog::lookup(&fact.input())?;
        if fact.problem.is_some()
            || rule.input != entry.rule.input
            || rule.kind != entry.rule.kind
            || rule.part != entry.rule.part
            || rule.property != entry.rule.property
            || rule.kind.as_deref()? != kind
            || rule.property.as_deref()? != property
        {
            return None;
        }
        // The host can explicitly join sources before calling the group.
        // Without a join, two declarations do not describe one shadow.
        if shadows::one_source(kind) && fact.from != first.fact.from {
            return None;
        }
        parts.push(projection::member(
            rule,
            fact.value.as_ref(),
            unit(&fact.unit).as_ref(),
            None,
            fact.value == Some(F::Null),
        )?);
    }
    let result = groups::compose(kind, &parts)?;
    Some(vec![Write {
        property: serde_json::from_value(property.into()).ok()?,
        value: serde_json::from_value(result.at("value").to_json()).ok()?,
    }])
}

macro_rules! kinds {
    ($($kind:literal),+ $(,)?) => {
        &[$(ValueKind { name: $kind, convert: |v, ctx| convert($kind, v, ctx) }),+]
    };
}

macro_rules! groups {
    ($($kind:literal => $reason:expr),+ $(,)?) => {
        &[$(GroupKind { name: $kind, unresolved: $reason, combine: |entries, ctx| combine($kind, entries, ctx) }),+]
    };
}

pub static AREA: Area = Area {
    selectors: &[],
    name: "declarations",
    controls: &[],
    kinds: kinds![
        "alignmentPosition",
        "attributedShadow",
        "cornerClip",
        "cssShadows",
        "flutterBlurRadius",
        "flutterShadows",
        "roundedClip",
        "translate",
    ],
    groups: groups![
        "fontAxisSet" => "A font variation axis is invalid",
        "labelShadow" => shadows::UNRESOLVED,
        "reactNativeShadow" => shadows::UNRESOLVED,
        "opacityProduct" => "A native opacity factor is invalid",
    ],
};
