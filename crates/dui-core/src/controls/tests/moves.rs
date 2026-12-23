use super::{Looks, expand_with, model};
use crate::motion::{Moment, Places, sample};
use crate::source_model::{ColorScheme, Node, SourceModel, StyleProperty, StyleValue};
use serde_json::{Value, json};

/// A bar whose pill goes from the left to the right in a second while the end is not known.
fn table(second: &Value) -> Looks {
    let table = json!({
        "schemaVersion": 1, "look": "own", "sources": { "page": "https://example.com" },
        "controls": { "progress-bar": { "source": "page", "root": { "parts": [{
            "name": "pill",
            "style": { "left": 0, "width": 8 },
            "moves": [{
                "only": ["indeterminate"],
                "timing": { "durationMs": 1000, "iterations": "infinite" },
                "keyframes": [
                    { "offset": 0, "style": { "left": -8 } },
                    { "offset": 1, "style": second },
                ],
            }],
        }] } } },
    });
    Looks::parse(&[&table.to_string()]).expect("a table")
}

fn drawn(looks: &Looks, state: &Value) -> Result<SourceModel, String> {
    let mut model = model(
        json!({ "kind": "progress-bar", "look": "own", "state": state }),
        &[],
        json!([]),
    );
    expand_with(&mut model, looks, ColorScheme::Light)?;
    crate::source_model::validate(&model).map_err(|errors| format!("{errors:?}"))?;
    Ok(model)
}

fn left(model: &SourceModel) -> f64 {
    let Node::Element(pill) = model.components[0].root.children()[0] else {
        panic!("no pill");
    };
    let mut lefts = pill
        .style
        .iter()
        .filter(|style| style.property == StyleProperty::Left);
    match lefts.next_back().map(|style| &style.value) {
        Some(StyleValue::Length { value, .. }) => *value,
        other => panic!("no length: {other:?}"),
    }
}

#[test]
fn a_part_moves_while_its_conditions_hold() {
    let looks = table(&json!({ "left": 100 }));
    let still = drawn(&looks, &json!([])).expect("a bar");
    assert!(still.animations.is_empty());
    let moving = drawn(&looks, &json!(["indeterminate"])).expect("a bar");
    assert_eq!(moving.animations.len(), 1);
    assert_eq!(
        left(&moving),
        0.0,
        "without a moment the part has its own style"
    );
    for (time_ms, expected) in [(0.0, -8.0), (500.0, 46.0), (1250.0, 19.0)] {
        let moment = Moment {
            time_ms,
            ..Moment::default()
        };
        let sampled = sample(&moving, &moment, |_| Places::new());
        assert!(sampled.notes.is_empty());
        assert_eq!(left(&sampled.model), expected, "at {time_ms}");
    }
}

#[test]
fn keyframes_have_the_same_properties() {
    let looks = table(&json!({ "left": 100, "width": 9 }));
    let undrawn = drawn(&looks, &json!(["indeterminate"])).expect("a placeholder");
    assert!(undrawn.animations.is_empty());
    let Node::Placeholder(place) = undrawn.components[0].root.children()[0] else {
        panic!("the bar is drawn");
    };
    assert!(
        place.reason.contains("other properties"),
        "{}",
        place.reason
    );
}
