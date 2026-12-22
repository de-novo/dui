//! The `transition-*` properties as one list (CSS Transitions 1 and 2).

use crate::animation::css_words;
use crate::easing::easing;
use crate::evaluation::split_top_level;
use crate::time::milliseconds;
use dui_core::source_model::animation::Easing;
use std::collections::BTreeMap;

/// How the change of one property, or of all of them, is stretched over time.
#[derive(Clone, Debug, PartialEq)]
pub struct ListedTransition {
    /// The property as written, lowercase unless it is a custom property; `all` for all.
    pub property: String,
    pub duration_ms: f64,
    pub delay_ms: f64,
    pub easing: Easing,
    /// `allow-discrete`: values without anything between them take the time too.
    pub discrete: bool,
}

/// The longhands of `transition`.
pub const LONGHANDS: [&str; 5] = [
    "transition-property",
    "transition-duration",
    "transition-timing-function",
    "transition-delay",
    "transition-behavior",
];

/// The list that the winning declarations give. A key is a longhand or `transition` with the
/// winning value; a longhand key wins over the shorthand. `Err` names the value that cannot
/// be read.
pub fn listed_transitions(
    declared: &BTreeMap<&str, &str>,
) -> Result<Vec<ListedTransition>, &'static str> {
    let items = shorthand_items(declared.get("transition").copied().unwrap_or("all"))
        .ok_or("transition")?;
    let list = |longhand: &'static str| declared.get(longhand).map(|raw| split_top_level(raw, ','));
    let properties: Vec<String> = match list("transition-property") {
        None => items.iter().map(|item| item.property.clone()).collect(),
        Some(names) => (names.ok_or("transition-property")?.into_iter())
            .map(property_name)
            .collect(),
    };
    let durations = column(list("transition-duration"), &items, milliseconds, |item| {
        item.duration_ms
    })
    .ok_or("transition-duration")?;
    let delays = column(list("transition-delay"), &items, milliseconds, |item| {
        item.delay_ms
    })
    .ok_or("transition-delay")?;
    let easings = column(list("transition-timing-function"), &items, easing, |item| {
        item.easing.clone()
    })
    .ok_or("transition-timing-function")?;
    let behaviors = column(list("transition-behavior"), &items, behavior, |item| {
        item.discrete
    })
    .ok_or("transition-behavior")?;
    let transitions = properties.into_iter().enumerate();
    Ok(transitions
        .filter(|(_, property)| property != "none")
        .map(|(index, property)| ListedTransition {
            property,
            duration_ms: durations[index % durations.len()].max(0.0),
            delay_ms: delays[index % delays.len()],
            easing: easings[index % easings.len()].clone(),
            discrete: behaviors[index % behaviors.len()],
        })
        .collect())
}

/// One longhand's list, or that part of every shorthand item.
fn column<T>(
    list: Option<Option<Vec<&str>>>,
    items: &[ListedTransition],
    parse: impl Fn(&str) -> Option<T>,
    part: impl Fn(&ListedTransition) -> T,
) -> Option<Vec<T>> {
    match list {
        None => Some(items.iter().map(part).collect()),
        Some(values) => values?.into_iter().map(parse).collect(),
    }
}

fn behavior(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "allow-discrete" => Some(true),
        "normal" => Some(false),
        _ => None,
    }
}

fn property_name(raw: &str) -> String {
    let name = raw.trim();
    if name.starts_with("--") {
        name.to_owned()
    } else {
        name.to_ascii_lowercase()
    }
}

fn shorthand_items(raw: &str) -> Option<Vec<ListedTransition>> {
    split_top_level(raw, ',')?.into_iter().map(item).collect()
}

fn item(raw: &str) -> Option<ListedTransition> {
    let (mut property, mut duration, mut delay) = (None, None, None);
    let (mut curve, mut discrete) = (None, None);
    for word in css_words(raw) {
        if let Some(time) = milliseconds(word) {
            let slot = if duration.is_none() {
                &mut duration
            } else {
                &mut delay
            };
            if slot.replace(time).is_some() {
                return None;
            }
        } else if curve.is_none()
            && let Some(easing) = easing(word)
        {
            curve = Some(easing);
        } else if discrete.is_none()
            && let Some(behavior) = behavior(word)
        {
            discrete = Some(behavior);
        } else if property.replace(property_name(word)).is_some() {
            return None;
        }
    }
    Some(ListedTransition {
        property: property.unwrap_or_else(|| "all".into()),
        duration_ms: duration.unwrap_or_default(),
        delay_ms: delay.unwrap_or_default(),
        easing: curve.or_else(|| easing("ease"))?,
        discrete: discrete.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(declared: &[(&'static str, &'static str)]) -> Vec<(String, f64, f64, bool)> {
        let declared = declared.iter().copied().collect();
        (listed_transitions(&declared).expect("a list").into_iter())
            .map(|t| (t.property, t.duration_ms, t.delay_ms, t.discrete))
            .collect()
    }

    #[test]
    fn the_shorthand_and_its_longhands_make_one_list() {
        assert_eq!(
            listed(&[(
                "transition",
                "opacity 1s linear, WIDTH 2s .5s allow-discrete"
            )]),
            [
                ("opacity".into(), 1000.0, 0.0, false),
                ("width".into(), 2000.0, 500.0, true)
            ]
        );
        assert_eq!(
            listed(&[("transition", "1s"), ("transition-delay", "-250ms")]),
            [("all".into(), 1000.0, -250.0, false)]
        );
        assert_eq!(listed(&[("transition", "none")]), []);
    }

    #[test]
    fn short_lists_repeat() {
        let list = listed(&[
            ("transition-property", "opacity, left, top"),
            ("transition-duration", "1s, 2s"),
        ]);
        assert_eq!(list[2], ("top".into(), 1000.0, 0.0, false));
    }

    #[test]
    fn an_unreadable_value_is_named() {
        let declared = [("transition-duration", "soon")].into_iter().collect();
        assert_eq!(listed_transitions(&declared), Err("transition-duration"));
    }
}
