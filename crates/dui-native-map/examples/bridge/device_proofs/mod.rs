//! Regression tests across the live widget converter and SDK value bindings.
use crate::calendar_proofs::run;
use serde_json::{Value as V, json};
mod android;
mod android_context;
mod around;
mod routes;
mod states;
fn node(kind: &str, args: V) -> V {
    json!({"type":kind,"arguments":args})
}
#[test]
fn composed_rows_keep_the_control_and_callback_on_the_correct_side() {
    let tile = json!({"title":"Wi-Fi","value":true,"onChanged":null,"secondary":"icon"});
    let mut leading = tile.clone();
    leading["controlAffinity"] = json!("ListTileControlAffinity.leading");
    let composed = |kind: &str, args: V| json!(["composed",[{"platform":"flutter","type":kind,"arguments":args}]]);
    let rows = run(vec![
        composed("material.SwitchListTile", tile),
        composed("material.SwitchListTile", leading),
        composed(
            "cupertino.CupertinoTextFormFieldRow",
            json!({"prefix":"Name","placeholder":"Ada"}),
        ),
        composed("material.Switch", json!({"value":true})),
    ]);
    let switch = node(
        "material.Switch",
        json!({"value":true,"onChanged":null,"materialTapTargetSize":"MaterialTapTargetSize.shrinkWrap"}),
    );
    assert_eq!(
        rows[0][0],
        json!({"title":"Wi-Fi","onChanged":null,"trailing":switch,"leading":"icon"})
    );
    assert_eq!(
        rows[1][0],
        json!({"title":"Wi-Fi","onChanged":null,"trailing":"icon","leading":switch})
    );
    assert_eq!(
        rows[2][0],
        json!({"prefix":"Name","child":node("cupertino.CupertinoTextField.borderless",json!({"placeholder":"Ada"}))})
    );
    assert_eq!(rows[3][1], true);
}
mod android_looks;
mod compose;
mod content;
mod context;
mod declarations;
mod dialogs;
mod frames;
mod gtk;
mod inheritance;
mod input_records;
mod modules;
mod motion;
mod pictures;
mod rich;
mod sdk;
mod shortcuts;
mod targets;
mod tree_tests;
mod verdicts;
mod visual;
mod windows;
mod windows_tree;
mod words;
