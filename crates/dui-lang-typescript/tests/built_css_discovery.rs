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
fn incomparable_lazy_groups_keep_cross_group_conflicts_unresolved() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/.vite/manifest.json",
        r#"{
          "a.js": {"css": ["assets/a.css", "assets/b.css"]},
          "c.js": {"css": ["assets/c.css", "assets/d.css"]}
        }"#,
    );
    write(dir.path(), "dist/assets/a.css", ".x{color:red}");
    write(dir.path(), "dist/assets/b.css", ".a{opacity:1}");
    write(dir.path(), "dist/assets/c.css", ".x{color:blue}");
    write(dir.path(), "dist/assets/d.css", ".b{opacity:1}");
    write(
        dir.path(),
        "src/index.tsx",
        r#"export const App = () => <div className="x" />;"#,
    );

    let model = extract(dir.path(), Path::new("src/index.tsx")).expect("extract");
    let rule_orders: Vec<_> = model
        .built_css_cascade
        .as_ref()
        .expect("cascade")
        .rules
        .iter()
        .filter(|rule| rule.selector == ".x")
        .map(|rule| {
            (
                rule.declarations[0].from.location.file.as_str(),
                rule.source_order,
            )
        })
        .collect();
    assert_eq!(rule_orders.len(), 2, "rules: {rule_orders:?}");
    assert_eq!(
        rule_orders[0].1, rule_orders[1].1,
        "incomparable groups must share source order: {rule_orders:?}"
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

#[test]
fn registered_properties_in_a_lazy_chunk_point_at_their_own_file() {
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
    write(
        dir.path(),
        "dist/assets/lazy.css",
        "@property --tone{syntax:\"*\";inherits:false;initial-value:#0000ff}\n.card{color:var(--tone)}\n",
    );
    write(
        dir.path(),
        "dist/assets/index.js",
        &vite_js(&[&[0]], &["assets/lazy.css"]),
    );
    let model = extract_fixture(dir.path());
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert_eq!(cascade.registered_properties.len(), 1);
    assert_eq!(
        cascade.registered_properties[0].location.file,
        "dist/assets/lazy.css"
    );
    m::validate(&model).expect("a combined built CSS model stays valid");
}

#[test]
fn exact_concatenation_in_hidden_build_output_proves_constituent_order() {
    let dir = tempfile::tempdir().expect("temp");
    let first = ".card{color:#ff0000}\n";
    let second = ".card{color:#0000ff}\n";
    write(
        dir.path(),
        ".next/dev/static/chunks/first.single.css",
        &format!("{first}/*# sourceMappingURL=first.single.css.map*/"),
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/second.single.css",
        &format!("{second}/*# sourceMappingURL=second.single.css.map*/"),
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/root-of-the-server.css",
        &format!("{first}{second}/*# sourceMappingURL=root-of-the-server.css.map*/"),
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/route-only.css",
        ".card{color:#ffff00}\n",
    );
    let model = extract_fixture(dir.path());
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#0000ff".into()
        }
    );
    let files = model
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "built-css-files")
        .expect("built css diagnostic");
    assert!(files.message.contains("first.single.css"));
    assert!(files.message.contains("second.single.css"));
    assert!(
        !files.message.contains("root-of-the-server.css"),
        "the redundant concatenated artifact must not duplicate its constituents: {}",
        files.message
    );
    assert!(
        !files.message.contains("route-only.css"),
        "an artifact outside the exact concatenation has no route-order proof: {}",
        files.message
    );
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unproven-built-css-order"),
        "exact concatenation is ordering proof: {:?}",
        model.diagnostics
    );
}
