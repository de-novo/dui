//! Keep part targets separate and preserve the originating source range.
use super::*;
fn android(value: f64, styled: bool, on: Option<&str>, disabled: bool) -> V {
    let text = format!("android:alpha=\"{value}\"");
    let file = if styled {
        "res/values/styles.xml"
    } else {
        "res/layout/a.xml"
    };
    let start = if disabled {
        80
    } else if on.is_some() {
        40
    } else {
        0
    };
    let mut row = json!({"platform":"Android","path":"R.attr.alpha","value":value,"from":{"syntax":"inline","text":text,"location":{"file":file,"start":start,"end":start+text.len(),"line":1,"column":1+start}}});
    if styled {
        row["styled"] = json!(true)
    }
    if let Some(key) = on {
        row["on"] = json!(key)
    }
    if disabled {
        row["state"] = json!("disabled")
    }
    row
}
#[test]
fn direct_writes_replace_only_the_same_target() {
    let direct = android(0.4, false, None, false);
    let child = android(0.7, true, Some("header/label"), false);
    let disabled = android(0.3, true, Some("header/label"), true);
    let old = android(0.9, true, None, false);
    for result in run(vec![
        json!(["convertElement", [[old, child, disabled, direct]]]),
        json!(["convertElement", [[direct, child, old, disabled]]]),
    ]) {
        let root = &result["style"];
        assert_eq!(root.as_array().expect("styles").len(), 1);
        assert_eq!(root[0]["value"]["value"], 0.4);
        assert_eq!(root[0]["from"], direct["from"]);
        let parts = result["parts"].as_array().expect("parts");
        assert_eq!(parts.len(), 2);
        for (part, row) in parts.iter().zip([&child, &disabled]) {
            assert_eq!(part["on"], row["on"]);
            assert_eq!(part.get("state"), row.get("state"));
            assert_eq!(part["style"][0]["value"]["value"], row["value"]);
            assert_eq!(part["style"][0]["from"], row["from"]);
        }
    }
}
#[test]
fn selected_text_keeps_conditions_references_and_unrelated_parts() {
    let text = "android:textColor=\"100,90,0,255\"";
    let from = json!({"syntax":"inline","text":text,"location":{"file":"res/layout/a.xml","start":0,"end":text.len(),"line":1,"column":1}});
    let mut color = json!({"property":"color","value":{"kind":"color","value":"#645a00ff"},"from":from,"when":{"colorScheme":"dark"}});
    let width =
        json!({"property":"width","value":{"kind":"length","value":22,"unit":"dp"},"from":from});
    let mut reason = from.clone();
    reason["reason"] = json!("Unresolved native style value or unit");
    let part = json!({"on":"indicator","style":[width],"unresolvedStyle":[]});
    let result = run(vec![
        json!(["observeHighlight",[{"style":[],"unresolvedStyle":[],"parts":[part,{"on":"selectedText","style":[color,width],"unresolvedStyle":[reason]}]}]]),
    ]);
    color["when"]["highlight"] = json!("selection");
    let mut gap = from;
    gap["reason"] = json!("width does not apply to the highlight of selected text");
    assert_eq!(
        result[0],
        json!([{"style":[color],"unresolvedStyle":[gap,reason],"parts":[part]},true,true,true,{"colorScheme":"dark"}])
    );
}
