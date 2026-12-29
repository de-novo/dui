//! The default is a constant selected by the element owning the input.
//! The input's own value (for example a tint color) belongs to another write.
use super::{
    convert::constant,
    fact::FactValue,
    reason::Reason,
    register::{Converted, SelectorKind},
    rules::Rule,
};

pub(crate) const SELECTOR: SelectorKind = SelectorKind {
    name: "owner",
    select,
};

pub(crate) const MISSING: &str = "Its SDK default depends on the owning view class, which the registry does not list for this owner";

pub(crate) fn meaning<'a>(
    owners: Option<&'a FactValue>,
    owner: Option<&str>,
) -> Option<&'a FactValue> {
    let value = owners?.field(owner.filter(|s| !s.is_empty())?)?;
    value.text().filter(|s| !s.is_empty()).map(|_| value)
}

fn select(rule: &Rule, owner: Option<&str>) -> Converted {
    let Some(property) = rule
        .property
        .as_deref()
        .and_then(|name| serde_json::from_value(name.into()).ok())
    else {
        return Converted::Unconverted(Reason::UnresolvedValue);
    };
    if rule.kind.as_deref() != Some(SELECTOR.name) {
        return Converted::Unconverted(Reason::UnresolvedValue);
    }
    let Some(value) = meaning(rule.rest.get("owners"), owner) else {
        return Converted::Unconverted(Reason::NotConvertedHere(MISSING.into()));
    };
    let Converted::Value(value) = constant(value) else {
        return Converted::Unconverted(Reason::UnresolvedValue);
    };
    if dui_core::source_model::accepts_style_value(property, &value) {
        Converted::Value(value)
    } else {
        Converted::Unconverted(Reason::UnresolvedValue)
    }
}
