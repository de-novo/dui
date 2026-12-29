//! How one Android view setting reads its value, its owner and its siblings.
use super::*;

fn length(value: impl Into<V>) -> V {
    json!({"kind":"length","value":value.into(),"unit":"dp"})
}
fn keyword(value: &str) -> V {
    json!({"kind":"keyword","value":value})
}
fn view(name: &str, kind: &str, value: V, unit: V, options: V) -> V {
    call_as(
        name,
        "android-host.convertView",
        json!([kind, value, unit, options]),
    )
}
fn plain(kind: &str, value: V, options: V) -> V {
    view("read", kind, value, undefined(), options)
}

#[test]
fn text_gravity_keeps_physical_edges_and_a_frame_needs_direction() {
    let options = json!({"owner":"android.widget.Button","target":"textAlign","siblings":unused()});
    let frame = json!({"container":{"tag":"FrameLayout"},"target":"justifySelf"});
    let right = merged(frame.clone(), json!({"direction":"rtl"}));
    let rows = run(vec![
        plain("viewGravity", json!("\u{feff}left | top"), options.clone()),
        plain("viewGravity", json!("\u{85}left | top"), options),
        plain("layoutGravity", json!("left"), frame.clone()),
        plain("layoutGravity", json!("left"), right),
        plain("layoutGravity", json!("top"), frame),
        nothing("read"),
        calls("unused"),
    ]);
    assert_eq!(value(&rows[0]), &keyword("left"));
    assert_eq!(value(&rows[1]), &undefined());
    assert_eq!(value(&rows[2]), &undefined());
    assert_eq!(value(&rows[3]), &keyword("end"));
    assert_eq!(rows[5], json!(true));
    assert_eq!(rows[6], json!([]));
}

#[test]
fn baseline_selection_stops_reading_siblings_in_a_column() {
    let siblings = returns("reads", json!({"value":"vertical"}));
    let options = json!({"owner":"LinearLayout","siblings":siblings});
    let rows = run(vec![
        plain("baselineAligned", json!(true), options),
        nothing("read"),
        calls("reads"),
    ]);
    assert_eq!(rows[1], json!(true));
    assert_eq!(
        rows[2],
        json!([["Android/R.attr.orientation",{"own":true}]])
    );
}

#[test]
fn a_null_divider_clears_thickness_but_a_missing_divider_does_not() {
    let options = json!({"owner":"ListView","axis":"vertical","aspect":"thickness"});
    let divider = |value| plain("divider", value, options.clone());
    let rows = run(vec![
        divider(V::Null),
        divider(undefined()),
        divider(number("NaN")),
        divider(json!({"solid":[1,2,3,4],"stroke":{}})),
        divider(json!([1, 2, 3, 4])),
        nothing("read"),
    ]);
    assert_eq!(value(&rows[0]), &length(0));
    for row in &rows[1..4] {
        assert_eq!(value(row), &undefined());
    }
    assert_eq!(rows[5], json!(true));
}

#[test]
fn a_tint_needs_a_plain_background_and_keeps_its_alpha() {
    let background = json!({"value":{"solid":[0,0,0,128]}});
    let siblings = looks_up("reads", json!({"Android/R.attr.background":background}));
    let ink = json!([1, 2, 3, 128]);
    let rows = run(vec![
        plain("backgroundTint", ink.clone(), json!({"siblings":siblings})),
        plain("backgroundTint", ink, json!({})),
    ]);
    assert_eq!(
        value(&rows[0]),
        &json!({"kind":"color","value":"#01020340"})
    );
    assert_eq!(value(&rows[1]), &undefined());
}

#[test]
fn explicit_zero_elevation_can_change_units_but_a_nonzero_base_cannot() {
    let raised = |base: i64| {
        let siblings = returns("reads", json!({"value":base,"unit":"px"}));
        view(
            "read",
            "raisedBy",
            json!(2),
            json!("dp"),
            json!({"siblings":siblings}),
        )
    };
    let rows = run(vec![raised(0), raised(1)]);
    assert_eq!(value(&rows[0]), &length(2));
    assert_eq!(value(&rows[1]), &undefined());
}

#[test]
fn outer_padding_reduces_the_size_and_becomes_a_margin() {
    let input = "Compose/androidx.compose.foundation.layout.PaddingKt.padding";
    let written = [
        ("width", length(32)),
        ("paddingStart", length(8)),
        ("background", keyword("clear")),
    ];
    let results: V = written
        .iter()
        .enumerate()
        .map(|(index, (property, value))| {
            let from = reference(&format!("facts.{index}"));
            json!({"input":input,"index":index,"style":{"from":from,"property":property,"value":value}})
        })
        .collect();
    let rows = run(vec![
        hold(
            "facts",
            json!([{"path":"width"},{"path":"padding"},{"path":"background"}]),
        ),
        call_as(
            "out",
            "modifiers.arrangeModifiers",
            json!([results, reference("facts")]),
        ),
        same(reference("out.results.1.style.from"), reference("facts.1")),
        same(reference("out.facts.0"), reference("facts.0")),
    ]);
    let out = value(&rows[1]);
    assert_eq!(out["results"][0]["style"]["value"], length(24));
    assert_eq!(out["results"][1]["style"]["property"], "marginStart");
    assert_eq!(rows[2], json!(true));
    assert_eq!(out["facts"][1]["path"], "outer padding");
    assert_eq!(rows[3], json!(true));
}
