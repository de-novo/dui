//! The room that a toolbar of Android keeps free at its two ends.

use super::*;

/// The room before the title of a bar with these numbers, and behind a button at its start.
fn before(look: &str, slots: &[&str], numbers: Value) -> Option<f64> {
    let control = json!({ "kind": "navigation-bar", "look": look, "numbers": numbers });
    let (name, property) = match look {
        "android-views" => ("texts", P::MarginStart),
        _ => ("titles", P::PaddingStart),
    };
    let model = drawn(control, slots);
    let mut style = part(root(&model), name).style.iter();
    let last = style.rfind(|one| one.property == property)?;
    match last.value {
        V::Length { value, .. } => Some(value),
        _ => None,
    }
}

#[test]
fn a_title_starts_at_the_inset_or_behind_the_button() {
    let look = "android-views";
    let alone = |numbers| before(look, &["title"], numbers);
    assert_eq!(alone(json!({})), Some(16.0));
    assert_eq!(alone(json!({ "inset-start": 40 })), Some(40.0));
    // The title keeps its own margin.
    assert_eq!(alone(json!({ "inset-start": 0 })), Some(4.0));

    // The button is 56dp wide, and the larger of the two insets counts behind it.
    let behind = |look, numbers| before(look, &["title", "leading"], numbers);
    assert_eq!(behind(look, json!({})), Some(16.0));
    assert_eq!(behind(look, json!({ "inset-start": 40 })), Some(16.0));
    assert_eq!(behind(look, json!({ "inset-start": 80 })), Some(24.0));
    assert_eq!(behind(look, json!({ "inset-navigation": 60 })), Some(4.0));

    let numbers = json!({ "inset-navigation": 72 });
    assert_eq!(behind("android-material", json!({})), Some(8.0));
    assert_eq!(behind("android-material", numbers.clone()), Some(20.0));
    assert_eq!(behind("android-material2", numbers), Some(16.0));
}

#[test]
fn the_buttons_at_the_end_stand_in_the_inset() {
    for look in ["android-views", "android-material", "android-material2"] {
        let numbers = json!({ "inset-end": 30, "inset-actions": 90 });
        let control = json!({ "kind": "navigation-bar", "look": look, "numbers": numbers });
        let model = drawn(control, &["title", "actions"]);
        let least = value(part(root(&model), "actions"), P::MinWidth);
        assert!(
            matches!(least, V::Length { value: 90.0, .. }),
            "{look}: {least:?}"
        );
    }
}
