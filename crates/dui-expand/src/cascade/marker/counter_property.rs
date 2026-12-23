//! The `list-item` entry of one `counter-*` declaration (CSS Lists 3 §4).

use super::snapshot::ElementSnapshot;
use dui_core::source_model as sm;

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

fn declaration_value(text: &str) -> &str {
    let Some((_, value)) = text.split_once(':') else {
        return text.trim();
    };
    let mut value = value.trim();
    if value.len() >= "!important".len()
        && value[value.len() - "!important".len()..].eq_ignore_ascii_case("!important")
    {
        value = value[..value.len() - "!important".len()].trim_end();
    }
    value.trim_end_matches(';').trim()
}

fn counter_ident(raw: &str) -> Option<(&str, bool)> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("reversed(list-item)") {
        return Some(("list-item", true));
    }
    if let Some(inner) = trimmed
        .strip_prefix("reversed(")
        .and_then(|value| value.strip_suffix(')'))
    {
        return Some((inner.trim(), true));
    }
    Some((trimmed, false))
}

fn parse_counter_atoms(
    raw: &str,
    allow_reversed: bool,
    default_value: i64,
) -> Result<Vec<CounterAtom>, ()> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    if raw.is_empty() || raw.contains('\\') {
        return Err(());
    }
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < words.len() {
        let Some((name, reversed)) = counter_ident(words[index]) else {
            return Err(());
        };
        if reversed && !allow_reversed {
            return Err(());
        }
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(());
        }
        index += 1;
        let mut value = default_value;
        let mut explicit_value = false;
        if index < words.len()
            && let Ok(integer) = words[index].parse::<i64>()
        {
            value = integer;
            explicit_value = true;
            index += 1;
        }
        if name == "list-item" {
            out.push(CounterAtom {
                reversed,
                value,
                explicit_value,
            });
        }
    }
    Ok(out)
}

pub(super) fn counter_property(
    snapshot: Option<&ElementSnapshot>,
    css_property: &str,
    allow_reversed: bool,
    default_value: i64,
) -> CounterProperty {
    let Some(snapshot) = snapshot else {
        return CounterProperty {
            present: false,
            atom: None,
            unknown: None,
        };
    };
    let entries: Vec<&sm::UnmodeledStyle> = snapshot
        .unmodeled_style
        .iter()
        .filter(|entry| entry.css_property == css_property)
        .collect();
    if entries.is_empty() {
        if snapshot
            .unresolved_style
            .iter()
            .any(|entry| entry.css_property.as_deref() == Some(css_property))
        {
            return CounterProperty {
                present: true,
                atom: None,
                unknown: Some(format!(
                    "the winning {css_property} declaration is not proven"
                )),
            };
        }
        return CounterProperty {
            present: false,
            atom: None,
            unknown: None,
        };
    }
    if entries.len() != 1 {
        return CounterProperty {
            present: true,
            atom: None,
            unknown: Some(format!(
                "multiple effective {css_property} declarations are not proven"
            )),
        };
    }
    // A proven unmodeled winner is also copied into unresolvedStyle as the
    // generic layout guard "unmodeled property …". That guard is not cascade
    // uncertainty: the paired unmodeled entry is exactly the winner evidence
    // this parser needs. Any non-paired unresolved entry remains conservative.
    let generic_guard = format!("unmodeled property {css_property}");
    if snapshot.unresolved_style.iter().any(|entry| {
        entry.css_property.as_deref() == Some(css_property)
            && !(entry.reason == generic_guard
                && entry.syntax == entries[0].syntax
                && entry.text == entries[0].text
                && entry.location == entries[0].location)
    }) {
        return CounterProperty {
            present: true,
            atom: None,
            unknown: Some(format!(
                "the winning {css_property} declaration is not proven"
            )),
        };
    }
    let raw = declaration_value(&entries[0].text);
    if !raw.contains("list-item") {
        if raw.contains("var(") || raw.contains("attr(") || raw.contains("reversed(") {
            return CounterProperty {
                present: true,
                atom: None,
                unknown: Some(format!(
                    "{css_property} may name the list-item counter through a value function"
                )),
            };
        }
        return CounterProperty {
            present: true,
            atom: None,
            unknown: None,
        };
    }
    match parse_counter_atoms(raw, allow_reversed, default_value) {
        Ok(mut atoms) => {
            // CSS Lists 3 §4.1: when one counter name occurs more than once in a
            // counter property, only the last occurrence is honored.
            let atom = atoms.pop();
            CounterProperty {
                present: true,
                atom,
                unknown: None,
            }
        }
        Err(()) => CounterProperty {
            present: true,
            atom: None,
            unknown: Some(format!(
                "the winning {css_property} value is not a proven counter list"
            )),
        },
    }
}
