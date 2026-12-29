//! Every assessed motion input names its place in the model or its reason.
use super::*;
#[test]
fn assessed_motion_inputs_have_a_place_or_a_reason() {
    let rules: V = serde_json::from_str(include_str!(
        "../../../../../rules/input/motion-inputs.v1.json"
    ))
    .expect("motion inventory");
    for table in rules["platforms"].as_object().expect("groups").values() {
        for rule in table.as_array().expect("rows") {
            let field = match rule["verdict"].as_str() {
                Some("converted" | "same-as") => "where",
                Some("needs-context" | "open" | "not-visual") => "note",
                _ => panic!("unrecognized inventory verdict {rule}"),
            };
            assert!(
                rule[field].as_str().is_some_and(|s| !s.is_empty()),
                "{rule}"
            )
        }
    }
}
