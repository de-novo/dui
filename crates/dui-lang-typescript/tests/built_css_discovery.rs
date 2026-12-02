//! Built-CSS discovery and cross-file cascade order fixtures.
use dui_core::source_model::{self as m, StyleValue as V};
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect(path);
}

fn project(root: &Path) {
    write(
        root,
        "src/App.tsx",
        "export default function App() { return <main className=\"card\">Card</main>; }\n",
    );
}

fn extract_fixture(root: &Path) -> m::SourceModel {
    project(root);
    extract(root, Path::new("src/App.tsx")).expect("extract")
}

fn root_element(model: &m::SourceModel) -> &m::Element {
    let component = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &component.root else {
        panic!("element root")
    };
    root
}

fn color(model: &m::SourceModel) -> &m::StyleDeclaration {
    root_element(model)
        .style
        .iter()
        .find(|declaration| declaration.property == m::StyleProperty::Color)
        .expect("color declaration")
}

fn vite_js(groups: &[&[usize]], table: &[&str]) -> String {
    let table = table
        .iter()
        .map(|path| format!("\"{path}\""))
        .collect::<Vec<_>>()
        .join(",");
    let calls = groups
        .iter()
        .map(|group| {
            format!(
                "preload(()=>import('./lazy.js'),__vite__mapDeps([{}]));",
                group
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "const __vite__mapDeps=(i,m=__vite__mapDeps,d=(m.f||(m.f=[{table}])))=>i.map(i=>d[i]);\n{calls}\n"
    )
}

#[test]
fn one_built_css_file_is_used() {
    let dir = tempfile::tempdir().expect("temp");
    write(dir.path(), "dist/assets/only.css", ".card{color:#00ff00}\n");
    let model = extract_fixture(dir.path());
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#00ff00".into()
        }
    );
    assert_eq!(
        model
            .built_css_cascade
            .as_ref()
            .expect("cascade")
            .rules
            .len(),
        1
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "built-css-files"
                && diagnostic.message == "dist/assets/only.css"),
        "files diagnostic: {:?}",
        model.diagnostics
    );
}

#[test]
fn linked_stylesheet_then_lazy_chunk_css_win_in_that_order() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head>
<script type="module" src="/assets/index.js"></script>
<link rel="stylesheet" href="/assets/linked.css">
</head><body></body></html>"#,
    );
    write(
        dir.path(),
        "dist/assets/linked.css",
        ".card{color:#ff0000}\n",
    );
    write(dir.path(), "dist/assets/lazy.css", ".card{color:#0000ff}\n");
    write(
        dir.path(),
        "dist/assets/index.js",
        &vite_js(&[&[0]], &["assets/lazy.css"]),
    );
    let model = extract_fixture(dir.path());
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#0000ff".into()
        }
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "built-css-files"
                && diagnostic.message.contains("dist/assets/linked.css")
                && diagnostic.message.contains("dist/assets/lazy.css")),
        "files diagnostic: {:?}",
        model.diagnostics
    );
}

#[test]
fn unproven_lazy_chunk_order_keeps_a_conflicting_value_unresolved() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head><script type="module" src="/assets/index.js"></script></head><body></body></html>"#,
    );
    write(
        dir.path(),
        "dist/assets/first.css",
        ".card{color:#ff0000}\n",
    );
    write(
        dir.path(),
        "dist/assets/second.css",
        ".card{color:#0000ff}\n",
    );
    write(
        dir.path(),
        "dist/assets/index.js",
        &vite_js(&[&[0], &[1]], &["assets/first.css", "assets/second.css"]),
    );
    let model = extract_fixture(dir.path());
    let declaration = color(&model);
    let V::Unresolved { reason, .. } = &declaration.value else {
        panic!("order-dependent color must stay unresolved: {declaration:?}")
    };
    assert_eq!(reason, "Cannot prove the winning built CSS cascade");
    assert!(
        model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unproven-built-css-order"),
        "unproven order diagnostic: {:?}",
        model.diagnostics
    );
    let table = model.built_css_cascade.as_ref().expect("cascade");
    assert_eq!(table.rules.len(), 2);
    assert_eq!(table.rules[0].source_order, table.rules[1].source_order);
}

#[test]
fn vite_manifest_can_identify_lazy_chunk_css() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/linked.css"></head><body></body></html>"#,
    );
    write(
        dir.path(),
        "dist/assets/linked.css",
        ".card{color:#ff0000}\n",
    );
    write(dir.path(), "dist/assets/lazy.css", ".card{color:#0000ff}\n");
    write(
        dir.path(),
        "dist/.vite/manifest.json",
        r#"{"src/lazy.ts":{"file":"assets/lazy.js","css":["assets/lazy.css"],"isDynamicEntry":true}}"#,
    );
    let model = extract_fixture(dir.path());
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#0000ff".into()
        }
    );
}

#[test]
fn html_link_order_beats_file_name_order() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head>
<link rel="stylesheet" href="/assets/z-first.css">
<link rel="stylesheet" href="/assets/a-second.css">
</head><body></body></html>"#,
    );
    write(
        dir.path(),
        "dist/assets/a-second.css",
        ".card{color:#0000ff}\n",
    );
    write(
        dir.path(),
        "dist/assets/z-first.css",
        ".card{color:#ff0000}\n",
    );
    let model = extract_fixture(dir.path());
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#0000ff".into()
        }
    );
}

#[test]
fn discovery_and_extraction_are_deterministic() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head>
<script type="module" src="/assets/index.js"></script>
<link rel="stylesheet" href="/assets/linked.css">
</head><body></body></html>"#,
    );
    write(
        dir.path(),
        "dist/assets/linked.css",
        ".card{color:#ff0000}\n",
    );
    write(dir.path(), "dist/assets/lazy.css", ".card{color:#0000ff}\n");
    write(
        dir.path(),
        "dist/assets/index.js",
        &vite_js(&[&[0]], &["assets/lazy.css"]),
    );
    project(dir.path());
    let first = extract(dir.path(), Path::new("src/App.tsx")).expect("first");
    let second = extract(dir.path(), Path::new("src/App.tsx")).expect("second");
    assert_eq!(
        serde_json::to_value(&first).expect("first json"),
        serde_json::to_value(&second).expect("second json")
    );
}
