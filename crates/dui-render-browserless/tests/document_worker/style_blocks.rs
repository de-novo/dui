//! Style elements that a script writes rule by rule.
use super::evaluate;
use serde_json::{Value, json};
use std::process::Command;

/// What `script` returns in a page with an empty style element, its `text` and a paragraph.
#[track_caller]
fn written(script: &str) -> Value {
    evaluate(
        &format!(
            "document.body.innerHTML = '<p>words</p>';
    const style = document.head.appendChild(document.createElement('style'));
    const text = style.appendChild(document.createTextNode(''));
    const color = () => getComputedStyle(document.querySelector('p')).color;
    color();
    {script}"
        ),
        json!({}),
        None,
    )
}

#[test]
fn a_sheet_that_a_script_writes_rule_by_rule_is_parsed_once() {
    // A page cannot see how often its sheets are parsed. Ask the DOM engine that parses them.
    let script = r#"
    import { JSDOM } from "jsdom";
    import StyleSheet from "jsdom/lib/generated/idl/CSSStyleSheet.js";
    import { parseStyleBlocksWhenRead } from "./style/style-blocks.mts";
    parseStyleBlocksWhenRead();
    let parsed = 0;
    const create = StyleSheet.createImpl;
    StyleSheet.createImpl = (...args) => { parsed += 1; return create(...args); };
    const { document } = new JSDOM("<!doctype html><style></style><p>words</p>", { pretendToBeVisual: true }).window;
    const style = document.querySelector("style");
    const text = style.appendChild(document.createTextNode(""));
    document.defaultView.getComputedStyle(document.querySelector("p")).color;
    parsed = 0;
    for (let rule = 0; rule < 50; rule++) text.data += `.rule-${rule}{color:red}`;
    const seen = [parsed, style.sheet.cssRules.length, document.styleSheets.length, document.styleSheets[0] === style.sheet];
    await Promise.resolve();
    console.log(JSON.stringify([...seen, parsed]));
"#;
    let result = Command::new("node")
        .current_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../adapters/browserless-execute"
        ))
        .args(["--input-type=module", "--eval", script])
        .output()
        .expect("node");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let seen: Value = serde_json::from_slice(&result.stdout).expect("observations");
    assert_eq!(seen, json!([0, 50, 1, true, 1]));
}

#[test]
fn a_computed_style_between_two_writes_has_the_rules_so_far() {
    let colors = written(
        "const seen = [];
    text.data += 'p{color:red}'; seen.push(color());
    text.data += 'p{color:blue}'; seen.push(color());
    text.data = ''; seen.push(color());
    return seen;",
    );
    assert_eq!(
        colors,
        json!(["rgb(255, 0, 0)", "rgb(0, 0, 255)", "rgb(0, 0, 0)"])
    );
}

#[test]
fn the_list_of_the_document_has_every_sheet_also_of_an_element_that_left() {
    let seen = written(
        "const { styleSheets } = document;
    text.data = 'p{color:red}';
    const other = document.head.appendChild(document.createElement('style'));
    other.textContent = 'p{color:blue}';
    // A list that was read before.
    const seen = [styleSheets.length, styleSheets[0]?.cssRules[0]?.cssText];
    text.data += 'p{top:0}';
    style.remove();
    return [...seen, style.sheet, document.styleSheets.length];",
    );
    assert_eq!(seen, json!([2, "p { color: red; }", null, 1]));
}

#[test]
fn rules_that_a_script_inserted_go_with_the_next_text_as_without_the_wait() {
    let colors = written(
        "text.data = 'p{color:red}';
    style.sheet?.insertRule('p{color:blue}', 1);
    const seen = [color()];
    text.data += 'a{top:0}';
    return [...seen, color()];",
    );
    assert_eq!(colors, json!(["rgb(0, 0, 255)", "rgb(255, 0, 0)"]));
}

#[test]
fn a_listener_hears_of_every_version_and_one_that_came_later_of_the_last() {
    let heard = written(
        "const task = async () => {
      for (let turn = 0; turn < 20; turn++) await new Promise((done) => setTimeout(done, 2));
    };
    await task();
    let heard = 0;
    text.data = 'p{color:red}';
    style.addEventListener('load', () => heard++);
    await task();
    const seen = [heard];
    text.data += 'a{top:0}';
    text.data += 'a{left:0}';
    await task();
    return [...seen, heard];",
    );
    assert_eq!(heard, json!([1, 3]));
}
