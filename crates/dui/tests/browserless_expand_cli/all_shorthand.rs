//! `all` resets every style, also one that no style sheet of the page names.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{element_with_id, expanded_root, style_entries};

/// The value that `property` has on the element `inner`, inside one with a `style` attribute.
fn inner_value(property: &str, css: &str, outer: &str) -> String {
    let html = format!(
        r#"<!doctype html><html><head><style>{css}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
    );
    let script = format!(
        r#"document.querySelector('main').innerHTML = `<div style="{outer}"><p id="inner">Two words</p></div>`;"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &html, &html, &script, &[]);
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand(root, "index.html#document", &out, &[]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let page = expanded_root(&out, "index.html#document");
    let inner = element_with_id(&page, "inner").expect("inner");
    let entries = style_entries(inner, property);
    entries
        .last()
        .map_or("none".to_owned(), |entry| entry["value"].to_string())
}

#[test]
fn all_initial_resets_a_style_that_only_a_style_attribute_names() {
    let outer =
        "word-spacing:9px;tab-size:3;caret-color:red;text-shadow:1px 1px red;word-break:break-all";
    let properties = [
        "wordSpacing",
        "tabSize",
        "caretColor",
        "textShadow",
        "wordBreak",
    ];
    for property in properties {
        // CSS Cascade 5 §3.2: `all` sets every property but `direction`, `unicode-bidi` and
        // the custom ones, so the value is the one of a page without the outer style.
        let reset = inner_value(property, "#inner{all:initial}", outer);
        let named = format!("#inner{{all:initial}} .other{{{outer}}}");
        assert_eq!(reset, inner_value(property, &named, ""), "{property}");
        let inherited = inner_value(property, "", outer);
        assert_ne!(reset, inherited, "{property}");
    }
}
