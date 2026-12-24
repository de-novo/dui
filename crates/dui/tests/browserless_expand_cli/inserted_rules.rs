//! Rules that scripts insert keep the text the script wrote.

use crate::expanded::{expanded_root, find_element_by_class};
use crate::fixture::{run_expand, write_fixture};
use crate::runtime_fixture::runtime_target_script;
use serde_json::Value;

fn target_after(script: &str) -> Value {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &runtime_target_script(script));
    let out = directory.path().join("inserted.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    find_element_by_class(&root, "runtime-order-target")
        .expect("target")
        .clone()
}

fn css_property_wins(element: &Value, name: &str) -> bool {
    element["style"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|entry| entry["cssProperty"] == name)
}

/// The object model of the execution runtime does not know every property of a browser. It
/// drops or renames such a declaration when it writes the rule out again.
#[test]
fn an_inserted_rule_keeps_properties_that_the_runtime_does_not_know() {
    let target = target_after(
        r#"
const style = document.createElement('style');
document.head.appendChild(style);
style.sheet.insertRule('.runtime-order-target{display:-webkit-box;overflow:hidden;-webkit-box-orient:vertical;-webkit-line-clamp:2}', 0);
"#,
    );
    assert!(
        css_property_wins(&target, "-webkit-line-clamp"),
        "{}",
        target["style"]
    );
}

/// A rule that a script changes after it was inserted is the changed rule.
#[test]
fn an_inserted_rule_that_changes_later_is_read_as_changed() {
    let target = target_after(
        r#"
const style = document.createElement('style');
document.head.appendChild(style);
style.sheet.insertRule('.runtime-order-target{font-size:12px}', 0);
style.sheet.cssRules[0].style.fontSize = '19px';
"#,
    );
    let sizes = target["style"].to_string();
    assert!(sizes.contains("19"), "{sizes}");
    assert!(!sizes.contains("12px"), "{sizes}");
}
