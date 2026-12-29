//! Parts of Compose controls and the room that a control without a callback gives up.
use super::*;

fn compose(kind: &str, given: V, colors: &str, members: &[(&str, V)]) -> V {
    let facts: V = members
        .iter()
        .map(|(name, value)| {
            json!({"platform":"Compose","path":format!("androidx.compose.material3.{colors}.{name}"),
                "value":value,"from":source()})
        })
        .collect();
    tree(
        json!({"platform":"compose","type":kind,"arguments":given,"facts":facts,
            "location":main_dart()}),
        convert(),
    )
}

#[test]
fn the_colors_of_compose_count_in_the_states_that_they_name() {
    let green = json!([0, 255, 0, 255]);
    let both = [
        ("checkedThumbColor", json!(RED)),
        ("uncheckedThumbColor", json!(BLUE)),
        ("disabledCheckedTrackColor", green.clone()),
        ("uncheckedBorderColor", green),
    ];
    let mut reversed = both.clone();
    reversed.reverse();
    let switch = |given, colors: &[_]| compose("Switch", given, "SwitchColors", colors);
    let rows = run(vec![
        switch(json!({"checked":true}), &both),
        switch(json!({"checked":false}), &both),
        switch(ordered(r#"{"checked":true,"enabled":false}"#), &both),
        switch(ordered(r#"{"enabled":false,"checked":true}"#), &reversed),
        compose(
            "TriStateCheckbox",
            ordered(r#"{"state":"Indeterminate","enabled":false}"#),
            "CheckboxColors",
            &[
                ("disabledIndeterminateBoxColor", json!(RED)),
                ("disabledCheckedBoxColor", json!(BLUE)),
            ],
        ),
    ]);
    assert_eq!(said(value(&rows[0])), ["thumb background #ff0000ff"]);
    assert_eq!(
        said(value(&rows[1])),
        ["thumb background #0000ffff", "track outlineColor #00ff00ff"]
    );
    assert_eq!(said(value(&rows[2])), ["track background #00ff00ff"]);
    // Keep the whole result from before the Rust migration, including the
    // source of the winning paint.
    let disabled = json!({
        "kind":"element","id":"root","tag":"Switch","location":main_dart(),
        "control":{
            "kind":"switch","look":"compose","state":["disabled","checked"],
            "parts":[{"part":"track","style":[{"property":"background",
                "value":{"kind":"color","value":"#00ff00ff"},"from":source()}]}]
        }
    });
    assert_eq!(value(&rows[2]), &disabled);
    assert_eq!(value(&rows[3]), &disabled);
    assert_eq!(said(value(&rows[4])), ["box background #ff0000ff"]);
}

#[test]
fn a_compose_control_with_a_callback_reports_nothing_and_one_without_takes_no_room_for_a_finger() {
    let quiet = [
        ("Checkbox", json!({"checked":true,"onCheckedChange":true})),
        ("RadioButton", json!({"selected":true,"onClick":true})),
        ("Slider", json!({"value":0.5,"onValueChange":true})),
        ("TextField", json!({"value":"Text","onValueChange":true})),
        (
            "FilterChip",
            json!({"selected":true,"label":"Chip","onClick":true}),
        ),
    ];
    // The look gives a box without that room less of its own.
    let small = [
        ("Checkbox", json!({"checked":true,"onCheckedChange":null})),
        ("TriStateCheckbox", json!({"state":"On","onClick":null})),
        ("RadioButton", json!({"selected":true,"onClick":null})),
    ];
    let switch = [("Switch", json!({"checked":true,"onCheckedChange":null}))];
    let rows = run([&quiet[..], &small, &switch]
        .concat()
        .into_iter()
        .map(|(kind, given)| {
            tree(
                json!({"platform":"compose","type":kind,"arguments":given,"location":main_dart()}),
                convert(),
            )
        })
        .collect());
    for ((kind, _), row) in quiet.iter().zip(&rows) {
        let shown = value(row);
        assert_eq!(member(shown, "unresolvedStyle"), undefined(), "{kind}");
        assert_eq!(member(shown, "style"), undefined(), "{kind}");
    }
    for ((kind, _), row) in small.iter().zip(&rows[quiet.len()..]) {
        let numbers = &value(row)["control"]["numbers"];
        assert_eq!(numbers, &json!({"shown-only":1}), "{kind}");
    }
    let first = &value(&rows[quiet.len() + small.len()])["style"][0];
    assert_eq!(first["property"], "minInteractiveSize");
    assert_eq!(first["value"]["value"], 0);
}
