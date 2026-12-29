//! Check block expansion through the same style converter as other platform proofs.
use super::*;
const STYLE: &str = "androidx.compose.foundation.style.";
fn request(facts: V, around: V) -> V {
    json!(["convertCase",[{"platform":"Compose","facts":facts,"around":around}]])
}
fn color(index: usize) -> V {
    let mut rgba = [0, 0, 0, 255];
    rgba[index] = 255;
    json!({"path":format!("{STYLE}AppearanceScope.background"),"value":rgba})
}
fn own(index: usize) -> V {
    let c = color(index);
    json!([c["path"], c["value"]])
}
fn block(name: &str, facts: V) -> V {
    json!([format!("{STYLE}StyleStateKt.{name}"),{"facts":facts}])
}
fn state(name: &str, value: impl Into<V>) -> V {
    json!([format!("{STYLE}StyleState.{name}"), value.into()])
}
fn blue_then(name: &str) -> V {
    json!([own(2), block(name, json!([color(0)]))])
}
fn check(cases: Vec<(V, usize)>) {
    let mut batch: Vec<_> = (0..3)
        .map(|i| request(json!([own(i)]), json!([])))
        .collect();
    batch.extend(cases.iter().map(|(q, _)| q.clone()));
    let rows = run(batch);
    let colors: Vec<_> = rows
        .iter()
        .map(|row| {
            let first = &row[0];
            assert!(first.get("open").is_none_or(|v| v == &json!([])), "{row}");
            let background = first["style"]
                .as_array()
                .expect("style")
                .iter()
                .rfind(|pair| pair[0] == "background")
                .expect("background");
            background[1]["value"].as_str().expect("color")
        })
        .collect();
    for ((case, i), color) in cases.iter().zip(&colors[3..]) {
        assert_eq!(colors[*i], *color, "{case}")
    }
}
#[test]
fn active_blocks_follow_source_order_and_skip_inactive_children() {
    let p = state("isPressed", true);
    let off = state("isPressed", false);
    let both = json!([p, state("isHovered", true)]);
    let pressed = block("pressed", json!([color(0)]));
    let hovered = block("hovered", json!([color(1)]));
    let nested = json!([
        own(2),
        block(
            "selected",
            json!([color(1),{"path":pressed[0],"value":pressed[1]}])
        )
    ]);
    let selected = state("isSelected", true);
    check(vec![
        (request(blue_then("pressed"), json!([p])), 0),
        (request(blue_then("pressed"), json!([off])), 2),
        (request(blue_then("pressed"), json!([p, off])), 2),
        (request(json!([pressed, own(2)]), both.clone()), 2),
        (request(json!([pressed, hovered]), both.clone()), 1),
        (request(json!([hovered, pressed]), both), 0),
        (request(nested.clone(), json!([selected, p])), 0),
        (request(nested.clone(), json!([selected, off])), 1),
        (request(nested, json!([state("isSelected", false)])), 2),
    ]);
}
fn by_key(key: &str, more: V) -> V {
    let mut value = more;
    value["key"] = json!(key);
    value["facts"] = json!([color(0)]);
    json!([own(2), [format!("{STYLE}StyleStateScope.state"), value]])
}
#[test]
fn toggle_custom_and_callback_states() {
    let toggle = |name: &str| {
        state(
            "triStateToggle",
            format!("androidx.compose.ui.state.ToggleableState.{name}"),
        )
    };
    let mut cases = Vec::new();
    for (name, around, i) in [
        ("disabled", state("isEnabled", false), 0),
        ("disabled", state("isDisabled", true), 0),
        ("disabled", state("isEnabled", true), 2),
        ("triStateToggleIndeterminate", toggle("Indeterminate"), 0),
        ("triStateToggleOff", toggle("On"), 2),
        ("checked", toggle("On"), 0),
        ("triStateToggleOn", state("isChecked", true), 0),
        ("checked", state("isChecked", false), 2),
    ] {
        cases.push((request(blue_then(name), json!([around])), i))
    }
    for (active, i) in [(true, 0), (false, 2)] {
        cases.push((
            request(
                by_key("Playing", json!({})),
                json!([[format!("{STYLE}StyleStateKey.processInteraction"),{"Playing":active}]]),
            ),
            i,
        ));
        cases.push((
            request(
                by_key(
                    &format!("{STYLE}StyleStateKey.Companion.Toggle"),
                    json!({"active":{"result":active}}),
                ),
                json!([]),
            ),
            i,
        ));
    }
    check(cases)
}
#[test]
fn unobserved_states_and_unavailable_code_remain_open() {
    let rows = run(vec![
        request(blue_then("pressed"), json!([])),
        request(
            blue_then("triStateToggleOff"),
            json!([state("isChecked", false)]),
        ),
        request(by_key("Playing", json!({})), json!([])),
        request(
            json!([own(2), [format!("{STYLE}StyleStateKt.pressed"), {}]]),
            json!([state("isPressed", true)]),
        ),
    ]);
    for row in &rows {
        assert_eq!(row[0]["open"].as_array().expect("unresolved").len(), 1)
    }
    assert!(
        rows[0][0]["open"][0]
            .as_str()
            .expect("reason")
            .ends_with(&format!("do not include {STYLE}StyleState.isPressed"))
    );
    assert!(
        rows[3][0]["open"][0]
            .as_str()
            .expect("reason")
            .starts_with(&format!("{STYLE}StyleStateKt.pressed is code of the app"))
    );
}
