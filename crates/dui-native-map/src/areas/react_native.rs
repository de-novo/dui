//! Typed facts use the same declaration reader as the browser adapter. Keep
//! this group separate from view-wide inputs, which may span declarations.
use crate::{
    FactUnit, FactValue as F, Unit,
    foundation::register::{Area, GroupEntry, GroupKind, KindContext, Write},
    inputs::declarations::Action,
};
use dui_core::source_model::StyleProperty;

mod values;

const SHADOW: &str = "reactNativeShadow";

pub(super) static AREA: Area = Area {
    name: "react-native",
    kinds: values::KINDS,
    controls: &[],
    groups: &[GroupKind {
        name: SHADOW,
        combine: shadow,
        unresolved: "Incomplete, ambiguous or invalid native text shadow",
    }],
};

fn shadow(group: &[GroupEntry<'_>], _: &KindContext<'_>) -> Option<Vec<Write>> {
    let source = &group.first()?.fact.from;
    let entries = group
        .iter()
        .map(|entry| {
            let fact = entry.fact;
            if fact.problem.is_some()
                || &fact.from != source
                || entry.rule.kind.as_deref() != Some(SHADOW)
            {
                return None;
            }
            let mut part = F::object([
                ("part", F::Text(entry.rule.part.clone()?)),
                ("value", fact.value.clone()?),
            ]);
            match &fact.unit {
                FactUnit::None => {}
                FactUnit::Known(Unit::Dp) => part.put("unit", F::Text("dp".into())),
                FactUnit::Known(_) | FactUnit::Unknown(_) => return None,
            }
            Some(part)
        })
        .collect::<Option<Vec<_>>>()?;
    let plan = Action::Group.read(&F::object([
        ("kind", F::Text(SHADOW.into())),
        ("entries", F::List(entries)),
    ]))?;
    Some(vec![Write {
        property: StyleProperty::TextShadow,
        value: serde_json::from_value(plan.at("value").to_json()).ok()?,
    }])
}
