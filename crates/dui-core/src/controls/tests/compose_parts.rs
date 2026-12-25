//! What Compose shows of a control by itself, and what only its app puts there.

use super::*;

fn compose(kind: &str, variant: Option<&str>, more: Value, slots: &[&str]) -> SourceModel {
    let mut control = json!({ "kind": kind, "look": "compose" });
    if let Some(variant) = variant {
        control["variant"] = json!(variant);
    }
    for (name, value) in more.as_object().into_iter().flatten() {
        control[name] = value.clone();
    }
    drawn(control, slots)
}

fn has(model: &SourceModel, name: &str) -> bool {
    let mut found = Vec::new();
    named(root(model), name, &mut found);
    !found.is_empty()
}

fn last(model: &SourceModel, property: P) -> Option<f64> {
    let mut style = root(model).style.iter();
    match &style.rfind(|one| one.property == property)?.value {
        V::Length { value, .. } | V::Number { value } => Some(*value),
        _ => None,
    }
}

#[test]
fn a_chip_shows_no_check_and_no_cross_of_its_own() {
    let chosen = json!({ "state": ["selected"] });
    for variant in ["filter", "input"] {
        let chip = compose("chip", Some(variant), chosen.clone(), &["label"]);
        assert!(!has(&chip, "check") && !has(&chip, "remove"), "{variant}");
    }
    let start = |variant| {
        let chip = compose("chip", Some(variant), chosen.clone(), &["label"]);
        last(&chip, P::PaddingStart)
    };
    assert_eq!([start("filter"), start("input")], [Some(15.0), Some(11.0)]);
}

#[test]
fn a_box_without_a_callback_takes_no_room_for_a_finger() {
    for kind in ["checkbox", "radio-button"] {
        let width = |more| last(&compose(kind, None, more, &[]), P::MinWidth);
        assert_eq!(width(json!({})), Some(48.0), "{kind}");
        let shown = json!({ "numbers": { "shown-only": 1 } });
        assert_eq!(width(shown), Some(24.0), "{kind}");
    }
}

#[test]
fn the_highest_row_holds_its_content_at_the_top() {
    let height = |slots: &[&str]| {
        let row = compose("list-row", None, json!({}), slots);
        last(&row, P::MinHeight)
    };
    assert_eq!(height(&["title"]), Some(56.0));
    assert_eq!(height(&["title", "overline"]), Some(72.0));
    assert_eq!(
        height(&["title", "overline", "supporting-text"]),
        Some(88.0)
    );
}

/// The dot at the end of the track is a part of the passed track, with steps too.
#[test]
fn the_last_dot_of_a_slider_has_the_color_of_the_passed_track() {
    let said = |part: &str, color: &str| {
        json!({ "part": part, "style": [{ "property": "background",
            "value": { "kind": "color", "value": color },
            "from": { "syntax": "inline", "text": "app", "location": location() } }] })
    };
    let more = json!({ "numbers": { "value": 0.5, "steps": 3 },
        "parts": [said("active-track", "#ff0000"), said("tick", "#00ff00")] });
    let slider = compose("slider", None, more, &[]);
    assert_eq!(paint(part(root(&slider), "stop")), "#ff0000");
}
