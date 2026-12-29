//! The `list-item` entry of one `counter-*` declaration (CSS Lists 3 §4).

use super::snapshot::ElementSnapshot;
use dui_core::source_model as sm;
use dui_css::content::{CounterValue, counter_value};

#[derive(Clone, Copy, Debug)]
pub(super) struct CounterAtom {
    pub(super) reversed: bool,
    pub(super) value: i64,
    pub(super) explicit_value: bool,
}

#[derive(Clone, Debug)]
pub(super) struct CounterProperty {
    pub(super) present: bool,
    pub(super) atom: Option<CounterAtom>,
    pub(super) unknown: Option<String>,
}

/// Resets and sets keep their last occurrence. Increments compound
/// across all occurrences, even when other names separate them.
fn list_atom(raw: &str, reset: bool, default: i64) -> Result<Option<CounterAtom>, ()> {
    let Some(CounterValue::List(list)) = counter_value(raw, reset) else {
        return Err(());
    };
    let mut result: Option<CounterAtom> = None;
    for entry in list.into_iter().filter(|item| item.name == "list-item") {
        let mut value = entry.value.unwrap_or(default);
        if default == 1
            && let Some(previous) = result
        {
            value = previous.value.checked_add(value).ok_or(())?;
        }
        result = Some(CounterAtom {
            value,
            reversed: entry.reversed,
            explicit_value: entry.value.is_some(),
        });
    }
    Ok(result)
}

impl CounterProperty {
    fn absent() -> Self {
        Self {
            present: false,
            atom: None,
            unknown: None,
        }
    }

    fn present(atom: Option<CounterAtom>) -> Self {
        Self {
            present: true,
            atom,
            unknown: None,
        }
    }

    fn unproven(reason: String) -> Self {
        Self {
            present: true,
            atom: None,
            unknown: Some(reason),
        }
    }
}

pub(super) fn counter_property(
    snapshot: Option<&ElementSnapshot>,
    css_property: &str,
    allow_reversed: bool,
    default_value: i64,
) -> CounterProperty {
    let Some(snapshot) = snapshot else {
        return CounterProperty::absent();
    };
    let entries: Vec<&sm::UnmodeledStyle> = snapshot
        .unmodeled_style
        .iter()
        .filter(|entry| entry.css_property == css_property)
        .collect();
    let mut unresolved = snapshot
        .unresolved_style
        .iter()
        .filter(|entry| entry.css_property.as_deref() == Some(css_property));
    let unproven_winner = || {
        CounterProperty::unproven(format!(
            "the winning {css_property} declaration is not proven"
        ))
    };
    let winner = match entries.as_slice() {
        [] if unresolved.next().is_some() => return unproven_winner(),
        [] => return CounterProperty::absent(),
        [winner] => *winner,
        _ => {
            return CounterProperty::unproven(format!(
                "multiple effective {css_property} declarations are not proven"
            ));
        }
    };
    // A proven unmodeled winner is also copied into unresolvedStyle as the
    // generic layout guard "unmodeled property …". That guard is not cascade
    // uncertainty: the paired unmodeled entry is exactly the winner evidence
    // this parser needs. Any non-paired unresolved entry remains conservative.
    let generic_guard = format!("unmodeled property {css_property}");
    if unresolved.any(|entry| {
        !(entry.reason == generic_guard
            && entry.syntax == winner.syntax
            && entry.text == winner.text
            && entry.location == winner.location)
    }) {
        return unproven_winner();
    }
    let raw = crate::cascade::line_clamp::declaration_text(&winner.text);
    match list_atom(raw, allow_reversed, default_value) {
        Ok(atom) => CounterProperty::present(atom),
        Err(()) => CounterProperty::unproven(format!(
            "the winning {css_property} value is not a proven counter list"
        )),
    }
}
