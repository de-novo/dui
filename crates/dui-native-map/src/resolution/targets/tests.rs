use super::super::{Action, F};
use serde_json::{Value, json};

fn plan(action: Action, request: Value) -> Value {
    let v: F = serde_json::from_value(request).expect("valid observations");
    action
        .read(&v)
        .map_or(Value::Null, |answer| answer.to_json())
}

#[test]
fn resource_precedence_and_derived_order_do_not_change_outer_source_order() {
    let derived = "Flutter/cupertino.CupertinoDialogAction.isDefaultAction";
    let color = "Flutter/painting.TextStyle.color";
    let result = plan(
        Action::Targets,
        json!([
            {"input":color, "styled":true},
            {"input":derived},
            {"input":color, "on":"title", "styled":true},
            {"input":color, "on":"titles"},
            {"input":color},
            {"input":color, "state":"off"},
            {"input":color, "on":"title/icon", "state":"off"},
            {"input":color, "on":"title", "state":"on"},
            {"model":true}
        ]),
    );
    assert_eq!(result[0], json!({"facts":[4,1],"outer":[],"ready":[8]}));
    assert_eq!(result[1]["facts"], json!([2]));
    // The prefix "titles" is not a parent. The other state is not in scope.
    assert_eq!(
        result[4],
        json!({"on":"title/icon","state":"off","facts":[6],
            "outer":[1,2,4,5,8],"ready":[]})
    );
    assert_eq!(result[5]["outer"], json!([1, 2, 4, 8]));
    assert_eq!(
        plan(Action::Targets, json!([])),
        json!([{"facts":[],"outer":[],"ready":[]}])
    );
}

#[test]
fn modifier_direction_comes_from_the_defining_entry() {
    let width = "Compose/androidx.compose.foundation.layout.SizeKt.width";
    let padding = "Compose/androidx.compose.foundation.layout.PaddingKt.padding";
    let frame = "iOS/SwiftUICore.View.frame(width:height:alignment:)";
    let inset = "iOS/SwiftUICore.View.padding(_:)";
    for (inputs, index, value) in [
        (json!([width, padding]), 0, "border-box"),
        (json!([padding, width]), 1, "content-box"),
        (json!([inset, "other", frame]), 2, "border-box"),
        (json!([frame, inset]), 0, "content-box"),
    ] {
        assert_eq!(
            plan(Action::BoxSizing, inputs),
            json!({"index":index,"value":{"kind":"keyword","value":value}})
        );
    }
    let mixed = plan(Action::BoxSizing, json!([inset, frame, inset]));
    assert_eq!(mixed["index"], 1);
    assert!(
        mixed["reason"]
            .as_str()
            .is_some_and(|s| s.contains("interleave"))
    );
    assert_eq!(
        plan(Action::BoxSizing, json!([width, "other"])),
        Value::Null
    );
}

#[test]
fn the_model_decides_which_declarations_apply_to_selected_text() {
    let answer = plan(
        Action::Highlights,
        json!([
            {"on":"cursor","properties":["color"]},
            {"on":"selectedText","properties":["textDecorationStyle","textStrokeWidth","width","unknown"]}
        ]),
    );
    assert!(answer[0].is_null());
    assert_eq!(answer[1]["when"], json!({"highlight":"selection"}));
    assert_eq!(
        answer[1]["reasons"],
        json!([
            null,
            null,
            "width does not apply to the highlight of selected text",
            "unknown does not apply to the highlight of selected text"
        ])
    );
}

#[test]
fn a_rejected_assignment_does_not_erase_the_last_accepted_one() {
    let input = "Android/R.attr.scaleType";
    let items = json!([
        {"at":0,"index":0,"input":input,"property":"objectFit"},
        {"at":1,"index":1,"input":input,"property":"objectFit"},
        {"at":2,"index":2,"input":input,"unresolved":true}
    ]);
    assert_eq!(
        plan(
            Action::Assignments,
            json!({"items":items,"facts":[input,input,input]})
        ),
        json!([{"at":1},{"at":2}])
    );
    let items = json!([
        {"at":0,"input":"Android/R.attr.lineSpacingExtra","index":0,"property":"lineSpacing"},
        {"at":1,"input":"Android/R.attr.lineHeight","index":1,"property":"lineHeight"}
    ]);
    assert_eq!(
        plan(Action::Overrides, json!({"items":items})),
        json!([{"at":1}])
    );
}
