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

#[test]
fn named_transitions_do_not_hide_a_resting_store_page() {
    let observed = support::observe(
        r#"
const sheet = document.createElement("style");
sheet.textContent = `
::view-transition-new(root) { animation-duration: .25s }
@media (prefers-reduced-motion: reduce) {
  ::view-transition-new(root) { animation-duration: .01ms !important }
}
::view-transition-new(customizer) { animation: none }
body { visibility: visible; animation-name: reveal }
`;
document.head.append(sheet);
const style = getComputedStyle(document.body);
return [style.visibility, style.animationName];
"#,
    );
    assert_eq!(observed, serde_json::json!(["visible", "reveal"]));
}

#[test]
fn chat_scroll_offsets_round_trip_without_layout() {
    let observed = support::observe(
        r#"
const list = document.createElement("div");
const root = document.documentElement;
const read = el => [el.scrollLeft, el.scrollTop];
const rows = [read(list), read(root)];
list.scrollTop = {valueOf() { list.scrollLeft = -2.5; return 48.25; }};
document.body.append(list);
root.scrollTop = "12";
root.scrollLeft = 3;
rows.push(read(list), read(root), read(list.cloneNode(true)));
list.scrollTop = NaN;
rows.push(Number.isNaN(list.scrollTop));
return rows;
"#,
    );
    assert_eq!(
        observed,
        serde_json::json!([[0, 0], [0, 0], [-2.5, 48.25], [3, 12], [0, 0], true])
    );
}

#[test]
fn adjacent_animation_values_keep_the_menu_animation_name() {
    let observed = support::observe(
        r#"
const sheet = document.createElement("style");
sheet.textContent = "body{--s:1px;--t:2px;margin:var(--s)var(--t);animation:enter var(--d,.15s)var(--e,ease)}";
document.head.append(sheet);
const style = getComputedStyle(document.body);
return [style.margin, style.animationName];
"#,
    );
    assert_eq!(observed, serde_json::json!(["1px 2px", "enter"]));
}
