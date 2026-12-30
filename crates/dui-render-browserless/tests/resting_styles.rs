//! The chart reads an unmasked path while transition rules are in the sheet.
mod support;

#[test]
fn transition_rules_leave_the_chart_at_rest() {
    let observed = support::observe(
        r#"
const sheet = document.createElement("style");
sheet.textContent = "::view-transition-new(*), ::view-transition-old(root) {animation-name: fade}";
document.head.append(sheet);
const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
document.body.append(path);
const style = getComputedStyle(path);
return [style.animationName || "none", style.getPropertyValue("mask") || "none"];
"#,
    );
    assert_eq!(observed, serde_json::json!(["none", "none"]));
}
