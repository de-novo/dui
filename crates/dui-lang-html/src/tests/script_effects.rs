//! What scripts change before the first visit is over, and what stays unproven.

use super::*;
use crate::{
    elements::literal,
    extraction::{extract, extract_with_assets},
};
use serde_json::Value;

#[test]
fn executable_scripts_keep_static_class_and_mount_evidence_closed() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><html class="shell"><head><script>document.body.dataset.ready = "1";</script></head><body><main class="reveal base"></main></body></html>"#,
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    let document = model.document_style.clone().expect("document style");
    assert!(
        document.mount_ancestors.iter().all(|facts| facts.closed),
        "executable document scripts do not open static mount ancestors: {document:#?}"
    );
    let root_node = &model
        .components
        .iter()
        .find(|component| component.id.ends_with("#document"))
        .expect("document")
        .root;
    let element = find_class(root_node, "reveal").expect("reveal element");
    assert!(
        element.class_evidence.is_none(),
        "static class attributes are closed authored evidence: {element:#?}"
    );
    assert!(
        element.prop_sources.is_empty(),
        "script presence alone must not open static attributes: {element:#?}"
    );
}

#[test]
fn script_free_static_documents_keep_closed_evidence() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><html><body><main class="card"></main></body></html>"#,
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    let document = model.document_style.clone().expect("document style");
    assert!(
        document.mount_ancestors.iter().all(|facts| facts.closed),
        "script-free mount ancestors stay closed: {document:#?}"
    );
    let root_node = &model
        .components
        .iter()
        .find(|component| component.id.ends_with("#document"))
        .expect("document")
        .root;
    let element = find_class(root_node, "card").expect("card element");
    assert!(element.class_evidence.is_none());
    assert!(element.prop_sources.is_empty());
}

#[test]
fn mount_ancestors_keep_static_facts_closed_when_script_values_are_unproven() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fs::write(root.join("style.css"), ".font-app{font-family:serif}").expect("css");
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><html class="dark" data-theme="dark"><head><link rel="stylesheet" href="./style.css"><script>document.documentElement.setAttribute("class", window.theme);</script></head><body class="font-app"><main>Hello</main></body></html>"#,
    )
    .expect("html");
    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    let document = extraction.model.document_style.expect("document style");
    let html = document
        .mount_ancestors
        .iter()
        .find(|facts| facts.tag == "html")
        .expect("html facts");
    assert_eq!(html.classes, vec!["dark".to_owned()]);
    assert_eq!(html.attributes.get("data-theme"), Some(&"dark".to_owned()));
    assert!(html.closed);
    let body = document
        .mount_ancestors
        .iter()
        .find(|facts| facts.tag == "body")
        .expect("body facts");
    assert_eq!(body.classes, vec!["font-app".to_owned()]);
    assert!(body.closed);

    let component = extraction
        .model
        .components
        .iter()
        .find(|component| component.id == "index.html#document")
        .expect("document component");
    let m::Node::Element(root_element) = &component.root else {
        panic!("document root must be the html element");
    };
    assert!(
        matches!(
            root_element.props.get("class"),
            Some(m::Expr::Opaque { .. })
        ),
        "test requires unproven runtime script evidence: {:?}",
        root_element.props.get("class")
    );
}

fn element_text(element: &m::Element) -> String {
    element
        .children
        .iter()
        .filter_map(|child| match child {
            m::Node::Text(text) => Some(text),
            _ => None,
        })
        .flat_map(|text| text.parts.iter())
        .filter_map(|part| match part {
            m::Expr::Literal { value } => value.as_str().map(str::to_owned),
            _ => None,
        })
        .collect()
}

fn script_fixture(script: Option<&str>, script_after_button: bool) -> m::Element {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    let button = r#"<button id="tab" class="tab-btn" aria-selected="false">Original</button>"#;
    let script_tag = script
        .map(|_| r#"<script src="./fixture.js"></script>"#)
        .unwrap_or("");
    if let Some(source) = script {
        fs::write(root.join("fixture.js"), source).expect("script");
    }
    let (before, after) = if script_after_button {
        (button, script_tag)
    } else {
        (script_tag, button)
    };
    fs::write(
        root.join("index.html"),
        format!("<!doctype html><html><body>{before}{after}</body></html>"),
    )
    .expect("html");
    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    let component = extraction
        .model
        .components
        .iter()
        .find(|component| component.id == "index.html#document")
        .expect("document");
    find_element_by_id(&component.root, "tab")
        .or_else(|| find_tag(&component.root, "button"))
        .expect("tab")
        .clone()
}

#[test]
fn proves_listener_only_script_mutations_are_not_first_visit() {
    let element = script_fixture(
        Some(
            r##"const tab = document.querySelector("#tab");
tab.addEventListener("click", () => {
  tab.setAttribute("aria-selected", "true");
  tab.textContent = "Clicked";
});"##,
        ),
        true,
    );
    assert_eq!(
        element.props.get("aria-selected"),
        Some(&literal(&Value::String("false".into())))
    );
    assert_eq!(element_text(&element), "Original");
}

#[test]
fn evaluates_bounded_domcontentloaded_mutations() {
    let element = script_fixture(
        Some(
            r##"document.addEventListener("DOMContentLoaded", () => {
  const tab = document.querySelector("#tab");
  tab.setAttribute("aria-selected", "true");
  tab.textContent = "Ready";
});"##,
        ),
        false,
    );
    assert_eq!(
        element.props.get("aria-selected"),
        Some(&literal(&Value::String("true".into())))
    );
    assert_eq!(element_text(&element), "Ready");
}

#[test]
fn keeps_unbounded_load_time_mutations_unknown() {
    let element = script_fixture(
        Some(
            r##"const tab = document.querySelector("#tab");
while (true) {
  tab.setAttribute("aria-selected", "true");
}"##,
        ),
        true,
    );
    assert!(matches!(
        element.props.get("aria-selected"),
        Some(m::Expr::Opaque { .. })
    ));
}

#[test]
fn keeps_unparsed_scripts_unknown() {
    let element = script_fixture(
        Some(
            r##"const tab = document.querySelector("#tab");
tab.setAttribute("aria-selected", "true");
if ({"##,
        ),
        true,
    );
    assert!(matches!(
        element.props.get("aria-selected"),
        Some(m::Expr::Opaque { .. })
    ));
}

#[test]
fn keeps_static_attributes_proven_when_there_is_no_script() {
    let element = script_fixture(None, true);
    assert_eq!(
        element.props.get("aria-selected"),
        Some(&literal(&Value::String("false".into())))
    );
    assert_eq!(element_text(&element), "Original");
}

#[test]
fn recovered_attributes_keep_diagnostics_and_independent_script_uncertainty() {
    let dir = tempfile::tempdir().expect("temp");
    for (attrs, incomplete) in [
        ("data-x data-x", false),
        ("data-x=1 data-x=2", true),
        ("class=first class=second", false),
        ("class=a class=b id=a id=b", true),
    ] {
        fs::write(
            dir.path().join("index.html"),
            format!(
                "<!doctype html><main {attrs}></main><script type=module src='./entry.js'></script>"
            ),
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|d| d.code == "html-parse-recovered")
        );
        let evidence = &model.document_style.as_ref().expect("style").style_evidence;
        let observed = &evidence
            .iter()
            .find(|e| e.screen == "route:/")
            .expect("screen")
            .observed;
        assert_eq!(
            observed.contains(&m::StyleEvidenceKind::IncompleteDocument),
            incomplete
        );
        assert!(observed.contains(&m::StyleEvidenceKind::UnprovenScript));
    }
}

#[test]
fn unproven_module_script_without_stylesheet_records_unproven_script_evidence() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(dir.path().join("entry.js"), "import './app.css';").expect("js");
    fs::write(
        dir.path().join("index.html"),
        concat!(
            "<!doctype html><html lang=\"en\"><head><title>App & UI</title></head>",
            "<body><div id=\"app\"></div><script type=\"module\" src=\"./entry.js\"></script></body></html>"
        ),
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|d| d.code == "html-parse-recovered"),
        "{:#?}",
        model.diagnostics
    );
    let evidence = &model
        .document_style
        .as_ref()
        .expect("document style")
        .style_evidence;
    assert!(
        evidence.iter().any(|entry| entry.screen == "route:/"
            && entry
                .observed
                .contains(&m::StyleEvidenceKind::UnprovenScript)),
        "unproven module script must be recorded in styleEvidence: {evidence:#?}"
    );
}

#[test]
fn first_visit_scripts_prove_entries_destructuring_tabindex_url_and_match_media_without_tainting_dom()
 {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::write(
        root.join("app.js"),
        r##"
const tabs = Array.from(document.querySelectorAll(".tab"));
for (const [index, tab] of tabs.entries()) {
  tab.id = "tab-" + index;
  tab.tabIndex = index === 0 ? 0 : -1;
}
const [firstTab, secondTab] = tabs;
firstTab.setAttribute("aria-selected", "true");
secondTab.setAttribute("aria-selected", "false");

const compare = document.querySelector("#compare");
const key = new URL(compare.href).searchParams.get("run");
if (key) {
  compare.href = "https://example.com/fixtures/" + encodeURIComponent(key);
}

const guide = document.querySelector("#guide");
guide.href = new URL("README.ko.md" + guide.hash, guide.href).href;

const phone = matchMedia("(max-width: 768px)");
const responsive = document.querySelector("#responsive");
const original = responsive.getAttribute("href");
const mobile = new URL(original, document.baseURI);
mobile.searchParams.set("width", responsive.dataset.phoneWidth);
const update = () => {
  responsive.setAttribute("href", phone.matches ? mobile.href : original);
};
update();
phone.addEventListener("change", update);
"##,
    )
    .expect("app.js");
    fs::write(
        root.join("index.html"),
        concat!(
            "<!doctype html><html><head><title>App</title><script src=\"./app.js\" defer></script></head>",
            "<body><main class=\"wrap\">",
            "<button class=\"tab\">One</button><button class=\"tab\">Two</button>",
            "<a id=\"compare\" class=\"link\" href=\"./demo/?run=coreui%20charts&view=compare\">Compare</a>",
            "<a id=\"guide\" class=\"link\" href=\"https://example.com/repo/README.md#start\">Guide</a>",
            "<a id=\"responsive\" class=\"btn\" href=\"./demo/?run=excalidraw\" data-phone-width=\"390\">Open</a>",
            "</main></body></html>"
        ),
    )
    .expect("index.html");

    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    m::validate(&extraction.model).expect("valid model");
    assert!(
        extraction.model.diagnostics.is_empty(),
        "clean script must produce no diagnostics: {:#?}",
        extraction.model.diagnostics
    );
    let evidence = &extraction
        .model
        .document_style
        .as_ref()
        .expect("document style")
        .style_evidence;
    assert!(
        evidence.iter().all(|entry| !entry
            .observed
            .contains(&m::StyleEvidenceKind::UnprovenScript)),
        "supported first-visit APIs must not mark the whole document unproven: {evidence:#?}"
    );
    let component = extraction
        .model
        .components
        .iter()
        .find(|component| component.id == "index.html#document")
        .expect("document");
    let main = find_class(&component.root, "wrap").expect("main.wrap class preserved");
    assert_eq!(main.tag, "main");
    let tab0 = find_element_by_id(&component.root, "tab-0").expect("tab-0");
    assert_eq!(tab0.props.get("tabindex").and_then(literal_str), Some("0"));
    assert_eq!(
        tab0.props.get("aria-selected").and_then(literal_str),
        Some("true")
    );
    let tab1 = find_element_by_id(&component.root, "tab-1").expect("tab-1");
    assert_eq!(tab1.props.get("tabindex").and_then(literal_str), Some("-1"));
    assert_eq!(
        tab1.props.get("aria-selected").and_then(literal_str),
        Some("false")
    );
    let compare = find_element_by_id(&component.root, "compare").expect("compare");
    assert_eq!(
        compare.props.get("href").and_then(literal_str),
        Some("https://example.com/fixtures/coreui%20charts")
    );
    let guide = find_element_by_id(&component.root, "guide").expect("guide");
    assert_eq!(
        guide.props.get("href").and_then(literal_str),
        Some("https://example.com/repo/README.ko.md#start")
    );
    let responsive = find_element_by_id(&component.root, "responsive").expect("responsive");
    assert_eq!(
        responsive.props.get("class").and_then(literal_str),
        Some("btn")
    );
    assert!(
        matches!(responsive.props.get("href"), Some(m::Expr::Opaque { .. })),
        "matchMedia().matches-dependent href must stay explicitly opaque: {:#?}",
        responsive.props.get("href")
    );

    let negative = script_fixture(
        Some(
            "const [head, ...rest] = [1, 2, 3]; document.querySelector('#tab').id = String(head);",
        ),
        true,
    );
    assert!(
        matches!(negative.props.get("class"), Some(m::Expr::Opaque { .. })),
        "unsupported rest destructuring must remain conservatively unproven"
    );
}

#[test]
fn search_params_filter_duplicate_keys_by_optional_value() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::write(
        root.join("index.html"),
        r#"<script defer src="./test.js"></script><img id="probe">"#,
    )
    .expect("html");
    fs::write(
        root.join("test.js"),
        r#"
            const p = new URLSearchParams('a=1&a=2&a=1&b=3');
            const x = document.querySelector('#probe');
            x.setAttribute('data-has', p.has('a','3') ? 'yes' : 'no');
            p.delete('a','1');
            x.setAttribute('data-left', p.toString());
            x.setAttribute('data-any', p.has('a', undefined) ? 'yes' : 'no');
            p.delete('a', undefined);
            x.setAttribute('data-rest', p.toString());
            x.setAttribute('data-unknown', p.has('b', location.href));
            p.delete('b', location.href);
            x.setAttribute('data-final', p.toString());
        "#,
    )
    .expect("script");
    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    let img = find_element_by_id(&extraction.model.components[0].root, "probe").expect("img");
    for (name, value) in [
        ("data-has", "no"),
        ("data-left", "a=2&b=3"),
        ("data-any", "yes"),
        ("data-rest", "b=3"),
    ] {
        assert_eq!(
            img.props.get(name).and_then(literal_str),
            Some(value),
            "{name}"
        );
    }
    for name in ["data-unknown", "data-final"] {
        assert!(
            matches!(img.props.get(name), Some(m::Expr::Opaque { .. })),
            "{name}"
        );
    }
}

#[test]
fn global_unknown_effects_do_not_restore_stale_image_assets() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::write(root.join("a.png"), b"\x89PNG\r\n\x1a\nlogo-bytes").expect("png");
    fs::write(
        root.join("index.html"),
        r#"<script defer src="./test.js"></script><img id="probe" src="./a.png">"#,
    )
    .expect("html");
    for mutation in ["removeAttribute('src')", "src = location.href"] {
        fs::write(
            root.join("test.js"),
            format!("document.querySelector('#probe').{mutation}; unknownCall();"),
        )
        .expect("script");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let json = extraction.model.to_json().expect("json");
        assert!(!json.contains("assetSrc"), "{mutation}");
        assert!(extraction.assets.is_empty());
    }
}
