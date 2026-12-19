//! Built-CSS discovery and cross-file cascade order fixtures.
use dui_core::source_model::{self as m, StyleValue as V};
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

static REMOTE_ENV_LOCK: Mutex<()> = Mutex::new(());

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
            value: "#00ff00".into(),
            css: None,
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
fn an_unterminated_first_file_does_not_hide_second_file_rules() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head>
<link rel="stylesheet" href="/assets/first.css">
<link rel="stylesheet" href="/assets/second.css">
</head><body></body></html>"#,
    );
    write(dir.path(), "dist/assets/first.css", ".card{color:#ff0000");
    write(
        dir.path(),
        "dist/assets/second.css",
        ".card{color:#0000ff}\n",
    );
    let model = extract_fixture(dir.path());
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#0000ff".into(),
            css: None,
        },
        "the second stylesheet's rule must still win in document order"
    );
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert!(
        cascade.rules.iter().any(|rule| {
            rule.selector == ".card"
                && rule.declarations[0].from.location.file == "dist/assets/second.css"
        }),
        "missing second-file cascade evidence: {:#?}",
        cascade.rules
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "unparseable-built-css"
                && diagnostic
                    .location
                    .as_ref()
                    .is_some_and(|location| location.file == "dist/assets/first.css")
        }),
        "the malformed first file must leave a located diagnostic: {:?}",
        model.diagnostics
    );
    insta::assert_json_snapshot!(model);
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
            value: "#0000ff".into(),
            css: None,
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
            value: "#0000ff".into(),
            css: None,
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
            value: "#0000ff".into(),
            css: None,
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
            value: "#0000ff".into(),
            css: None,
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

#[test]
fn built_css_ignores_source_build_time_stylesheets_and_emits_no_css_parse_diagnostics() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "node_modules/framework-css/package.json",
        r#"{"name":"framework-css","exports":{".":{"style":"./index.css"}}}"#,
    );
    write(
        dir.path(),
        "node_modules/framework-css/index.css",
        "@layer theme { @theme default { --color-a: #111; } }\n@custom-variant dark (&:where(.dark, .dark *));\n",
    );
    write(
        dir.path(),
        "src/app.css",
        "@import \"framework-css\";\n@theme { --color-ink: #0f172a; }\n@utility panel { padding: 12px; }\n",
    );
    write(
        dir.path(),
        "src/App.tsx",
        "import \"./app.css\";\nexport default function App() { return <main className=\"card\">Card</main>; }\n",
    );
    write(
        dir.path(),
        "dist/assets/index.css",
        ".card{color:#00aa55}\n",
    );

    let model = extract(dir.path(), Path::new("src/App.tsx")).expect("extract");
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#00aa55".into(),
            css: None,
        }
    );
    assert!(
        model
            .files
            .iter()
            .all(|file| { !file.path.ends_with(".css") || file.path == "dist/assets/index.css" }),
        "source stylesheets should not be loaded when built CSS exists: {:?}",
        model.files.iter().map(|f| &f.path).collect::<Vec<_>>()
    );
    assert!(
        model.diagnostics.iter().all(|diagnostic| {
            diagnostic.code != "parse-error"
                && diagnostic.code != "unsupported-stylesheet"
                && diagnostic.code != "stylesheet-needs-build"
        }),
        "unexpected CSS diagnostics when built CSS exists: {:?}",
        model.diagnostics
    );
}

#[test]
fn without_a_build_bare_workspace_import_resolves_and_build_time_css_stays_unresolved() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "package.json",
        r#"{"name":"app","private":true,"workspaces":["packages/*"]}"#,
    );
    write(
        dir.path(),
        "packages/tokens/package.json",
        r#"{"name":"@ws/tokens","exports":{"./styles.css":"./styles.css"}}"#,
    );
    write(
        dir.path(),
        "packages/tokens/styles.css",
        ":root { --surface: #f8fafc; }\n.panel { background-color: var(--surface); }\n",
    );
    write(
        dir.path(),
        "src/app.css",
        "@import \"uninstalled-css-framework\";\n@import \"@ws/tokens/styles.css\";\n@theme { --color-brand: #1d4ed8; }\n@utility frame { padding: 16px; }\nbody { background-color: var(--surface); }\n",
    );
    write(
        dir.path(),
        "src/App.tsx",
        "import \"./app.css\";\nexport default function App() { return <main className=\"panel frame\">Card</main>; }\n",
    );

    let model = extract(dir.path(), Path::new("src/App.tsx")).expect("extract");
    assert!(
        model
            .files
            .iter()
            .any(|file| file.path == "packages/tokens/styles.css"),
        "expected bare workspace stylesheet import to resolve: {:?}",
        model.files.iter().map(|f| &f.path).collect::<Vec<_>>()
    );
    assert!(
        model.diagnostics.iter().all(|diagnostic| {
            diagnostic.code != "parse-error"
                && diagnostic.code != "unsupported-stylesheet"
                && diagnostic.code != "unsupported-font-resource"
        }),
        "unexpected parse/font diagnostics: {:?}",
        model.diagnostics
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "stylesheet-needs-build"),
        "expected stylesheet-needs-build diagnostic: {:?}",
        model.diagnostics
    );
    let root = root_element(&model);
    assert!(
        root.unresolved_style
            .iter()
            .any(|item| item.text == "frame" && item.reason == "stylesheet needs a build"),
        "expected unresolved class with reason: {:?}",
        root.unresolved_style
    );
    assert!(
        root.style.iter().all(|decl| matches!(
            &decl.value,
            V::Unresolved { reason, .. } if reason == "stylesheet needs a build"
        )),
        "expected stylesheet declarations affected by build-time CSS to stay unresolved: {:?}",
        root.style
    );
}

#[test]
fn one_unparseable_built_stylesheet_marks_only_that_sheet_incomplete_and_keeps_others() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/index.html",
        "<!doctype html><html><head>\
         <link rel=\"stylesheet\" href=\"/assets/base.css\">\
         <link rel=\"stylesheet\" href=\"/assets/broken.css\">\
         </head><body><div id=\"root\"></div></body></html>",
    );
    write(dir.path(), "dist/assets/base.css", ".card{color:#00aa55}");
    write(
        dir.path(),
        "dist/assets/broken.css",
        ".other{padding:8px}.bad{color:}",
    );
    write(
        dir.path(),
        "src/App.tsx",
        "export default function App() { return <main className=\"card\">Card</main>; }\n",
    );

    let model = extract(dir.path(), Path::new("src/App.tsx"))
        .expect("one broken built stylesheet must not abort the map");
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#00aa55".into(),
            css: None,
        }
    );
    let evidence = &model
        .document_style
        .as_ref()
        .expect("document_style")
        .style_evidence;
    assert!(
        evidence.iter().any(|entry| {
            entry
                .unreadable_stylesheets
                .iter()
                .any(|s| s.href == "dist/assets/broken.css")
                && !entry
                    .unreadable_stylesheets
                    .iter()
                    .any(|s| s.href == "dist/assets/base.css")
        }),
        "only broken.css should be marked incomplete: {evidence:#?}"
    );
}

#[test]
fn exact_concatenation_links_constituent_font_evidence_to_the_loaded_artifact() {
    let dir = tempfile::tempdir().expect("temp");
    let font_face =
        "@font-face{font-family:Contained Proof;src:url(font.woff2) format(\"woff2\")}\n";
    let plain = ".card{color:#0000ff}\n";
    write(dir.path(), "dist/assets/part-one.css", font_face);
    write(dir.path(), "dist/assets/part-two.css", plain);
    write(
        dir.path(),
        "dist/assets/bundle.css",
        &format!("{font_face}{plain}"),
    );
    write(dir.path(), "dist/assets/font.woff2", "wOF2fixture");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/bundle.css"></head><body></body></html>"#,
    );

    let model = extract_fixture(dir.path());
    let document = model.document_style.as_ref().expect("document style");
    assert_eq!(document.stylesheet_containers.len(), 2);
    let proof = document
        .stylesheet_containers
        .iter()
        .find(|proof| proof.stylesheet == "dist/assets/part-one.css")
        .expect("part-one containment proof");
    assert_eq!(proof.artifact, "dist/assets/bundle.css");
    assert_eq!(proof.artifact_sha256.len(), 64);
    assert_eq!(proof.stylesheet_sha256.len(), 64);
    assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
    let face = &document.font_faces[0];
    assert_eq!(face.stylesheet.as_deref(), Some("dist/assets/part-one.css"));
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&m::FontFaceScreenApplicability::Applies),
        "the linked combined artifact represents its proven constituent"
    );
    assert!(
        document
            .font_faces
            .iter()
            .all(|face| face.stylesheet.as_deref() != Some("dist/assets/bundle.css")),
        "the redundant combined artifact must not duplicate constituent font faces"
    );
}

#[test]
fn initial_local_sheets_do_not_consume_the_imported_sheet_bound() {
    let dir = tempfile::tempdir().expect("temp");
    for index in 0..17 {
        write(
            dir.path(),
            &format!("dist/assets/sheet-{index}.css"),
            &format!(".card{{margin:{index}px}}\n"),
        );
    }
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head></head><body></body></html>"#,
    );
    let model = extract_fixture(dir.path());
    assert!(
        !model.diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("stylesheet import bound exceeded")),
        "initial local sheets must not hit the imported-sheet bound: {:?}",
        model.diagnostics
    );
}

#[test]
fn imported_sheets_still_have_a_bound() {
    let dir = tempfile::tempdir().expect("temp");
    let imports = (0..17)
        .map(|index| format!("@import \"../../src/imports/sheet-{index}.css\";"))
        .collect::<Vec<_>>()
        .join("\n");
    write(dir.path(), "dist/assets/root.css", &imports);
    for index in 0..17 {
        write(
            dir.path(),
            &format!("src/imports/sheet-{index}.css"),
            ".card{color:#0000ff}\n",
        );
    }
    let model = extract_fixture(dir.path());
    assert!(
        model.diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("stylesheet import bound exceeded")),
        "the seventeenth imported sheet must remain bounded: {:?}",
        model.diagnostics
    );
}

#[test]
fn exact_font_rule_and_asset_inclusion_links_compiler_transformed_output() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "dist/assets/part.css",
        "@font-face {\n  font-family: Transform Proof;\n  font-style: normal;\n  font-weight: 400;\n  font-display: swap;\n  unicode-range: U+00-FF, U+100-1FF;\n  src: url(\"font.woff2\") format(\"woff2\");\n}\n.original-class { color: red; }\n",
    );
    write(
        dir.path(),
        "dist/assets/bundle.css",
        "@font-face{font-family:Transform Proof;font-style:normal;font-weight:400;font-display:swap;unicode-range:U+00-FF,U+100-1FF;src:url(font.woff2) format(\"woff2\")}.compiled_class{color:red}",
    );
    write(dir.path(), "dist/assets/font.woff2", "wOF2fixture");
    write(
        dir.path(),
        "dist/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/bundle.css"></head><body></body></html>"#,
    );
    let model = extract_fixture(dir.path());
    let face = model
        .document_style
        .as_ref()
        .and_then(|document| document.font_faces.first())
        .expect("font face");
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&m::FontFaceScreenApplicability::Applies),
        "the linked artifact reproduces the face rule and identical asset bytes"
    );
}

#[test]
fn generated_nested_html_uses_the_mounted_font_output_once() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        ".next/dev/static/chunks/part.css",
        "@font-face {\n  font-family: Nested Proof;\n  font-style: normal;\n  font-weight: 400;\n  font-display: swap;\n  unicode-range: U+00-FF, U+100-1FF;\n  src: url(\"../media/font.woff2\") format(\"woff2\");\n}\n",
    );
    write(
        dir.path(),
        ".next/static/chunks/bundle.css",
        "@font-face{font-family:Nested Proof;font-style:normal;font-weight:400;font-display:swap;unicode-range:U+00-FF,U+100-1FF;src:url(../media/font.woff2) format(\"woff2\")}",
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/plain.css",
        ".plain{color:#000000}\n",
    );
    write(
        dir.path(),
        ".next/dev/static/chunks/root-of-the-server.css",
        "@font-face {\n  font-family: Nested Proof;\n  font-style: normal;\n  font-weight: 400;\n  font-display: swap;\n  unicode-range: U+00-FF, U+100-1FF;\n  src: url(\"../media/font.woff2\") format(\"woff2\");\n}\n.plain{color:#000000}\n",
    );
    write(
        dir.path(),
        ".next/dev/static/media/font.woff2",
        "wOF2fixture",
    );
    write(dir.path(), ".next/static/media/font.woff2", "wOF2fixture");
    write(
        dir.path(),
        ".next/server/app/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/_next/static/chunks/bundle.css"></head><body></body></html>"#,
    );
    let model = extract_fixture(dir.path());
    let document = model.document_style.as_ref().expect("document style");
    let face = document
        .font_faces
        .iter()
        .find(|face| face.stylesheet.as_deref() == Some(".next/static/chunks/bundle.css"))
        .expect("the linked artifact owns the face");
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| &evidence.status),
        Some(&m::FontFaceScreenApplicability::Applies),
        "the generated document's mounted artifact reproduces the face and asset: {face:#?}"
    );
    assert_eq!(
        document.font_faces.len(),
        1,
        "the unlinked copy must not duplicate the linked font face"
    );
    assert!(
        document.style_evidence.is_empty(),
        "unrepresented compiler output must not become static cascade evidence"
    );
}

#[test]
fn generated_html_and_its_independent_link_are_both_retained() {
    let dir = tempfile::tempdir().expect("temp");
    let first = ".a{color:#ff0000}\n";
    let second = ".b{color:#0000ff}\n";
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
        ".next/static/chunks/linked.css",
        ".linked{color:#00ff00}\n",
    );
    write(
        dir.path(),
        ".next/server/app/index.html",
        r#"<!doctype html><html><head><link rel="stylesheet" href="/_next/static/chunks/linked.css"></head><body></body></html>"#,
    );
    let model = extract_fixture(dir.path());
    let cascade = model.built_css_cascade.as_ref().expect("linked cascade");
    assert_eq!(cascade.rules.len(), 1);
    assert_eq!(
        cascade.rules[0].declarations[0].from.location.file,
        ".next/static/chunks/linked.css"
    );
    m::validate(&model).expect("valid provenance");
    assert!(
        model
            .files
            .iter()
            .any(|file| file.path == ".next/server/app/index.html"),
        "the generated document is owner evidence: {:?}",
        model
            .files
            .iter()
            .map(|file| &file.path)
            .collect::<Vec<_>>()
    );
}

fn seed_remote(cache: &Path, url: &str, content_type: &str, body: &[u8]) {
    seed_remote_typed(cache, url, Some(content_type), body);
}

fn seed_remote_typed(cache: &Path, url: &str, content_type: Option<&str>, body: &[u8]) {
    use sha2::{Digest, Sha256};
    // A font fetch is CORS-mode, so a font URL seeds the response to a request carrying
    // the document origin; offline replay finds it under the CORS cache key.
    let font_url = [".ttf", ".otf", ".woff", ".woff2"]
        .iter()
        .any(|ext| url.ends_with(ext));
    dui_built_css::remote::store(
        cache,
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: content_type.map(str::to_owned),
            access_control_allow_origin: Some("*".into()),
            request_origin: font_url.then(|| dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: format!("{:x}", Sha256::digest(body)),
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".into(),
            replayed: false,
        },
    )
    .expect("remote cache entry");
}

fn remote_fixture(root: &Path, remote_url: &str) {
    project(root);
    write(
        root,
        "dist/index.html",
        &format!(
            r#"<!doctype html><html><head>
<style>.inline{{color:#000000}}</style>
<link rel="stylesheet" href="{remote_url}">
<link rel="stylesheet" href="/assets/local.css">
</head><body></body></html>"#
        ),
    );
    write(root, "dist/assets/local.css", ".card{color:#00ff00}\n");
}

fn remote_env(cache: &Path, offline: bool) {
    // SAFETY: these tests are the only extraction fixtures in this binary that read remote
    // stylesheets; other extraction fixtures either have no remote link or tolerate a miss.
    unsafe {
        std::env::set_var("DUI_REMOTE_CACHE", cache);
        std::env::set_var("DUI_OFFLINE", if offline { "1" } else { "0" });
    }
}

fn clear_remote_env() {
    // SAFETY: paired with remote_env in the same test.
    unsafe {
        std::env::remove_var("DUI_REMOTE_CACHE");
        std::env::remove_var("DUI_OFFLINE");
    }
}

#[test]
fn cached_remote_stylesheet_enters_the_static_cascade_in_document_order() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/remote.css";
    remote_fixture(dir.path(), url);
    seed_remote(cache.path(), url, "text/css", b".card{color:#0000ff}\n");
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    assert_eq!(
        color(&model).value,
        V::Color {
            value: "#00ff00".into(),
            css: None,
        },
        "the later local stylesheet must outrank the earlier remote sheet"
    );
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert!(
        cascade.unknown_sheets.is_empty(),
        "cached readable sheet must not stay unknown: {:#?}",
        cascade.unknown_sheets
    );
    assert!(
        cascade.rules.iter().any(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration
                    .from
                    .location
                    .file
                    .starts_with("remote-stylesheet/")
            })
        }),
        "remote rules must carry the synthetic model-file location"
    );
    let document = model.document_style.as_ref().expect("document style");
    assert!(
        document.style_evidence.iter().any(|evidence| {
            evidence.readable_stylesheets.iter().any(|sheet| {
                sheet.href.as_deref() == Some(url)
                    && sheet
                        .cascade_file
                        .as_deref()
                        .is_some_and(|path| path.starts_with("remote-stylesheet/"))
            })
        }),
        "remote sheet must be recorded as readable evidence"
    );
    let resource = document
        .remote_resources
        .iter()
        .find(|resource| resource.url == url)
        .expect("remote stylesheet provenance");
    assert_eq!(resource.final_url, url);
    assert_eq!(resource.content_type.as_deref(), Some("text/css"));
    assert_eq!(resource.sha256.len(), 64);
    assert!(
        model.files.iter().any(|file| {
            file.path.starts_with("remote-stylesheet/") && file.sha256 == resource.sha256
        }),
        "the synthetic cascade file carries the fetched body hash"
    );
}

#[test]
fn uncached_offline_remote_stylesheet_stays_unknown_with_the_offline_reason() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/missing.css";
    remote_fixture(dir.path(), url);
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("unknown remote sheet");
    assert_eq!(
        sheet.position, 1,
        "the inline style owner is position zero, so the remote link is position one"
    );
    assert!(
        sheet
            .reason
            .contains("offline: the remote resource cache has no copy"),
        "precise offline reason: {}",
        sheet.reason
    );
    let document = model.document_style.as_ref().expect("document style");
    assert!(
        document.style_evidence.iter().any(|evidence| {
            evidence
                .unreadable_stylesheets
                .iter()
                .any(|entry| entry.href == url && entry.reason.contains("offline"))
        }),
        "document evidence must keep the precise offline reason"
    );
}

#[test]
fn cached_remote_stylesheet_without_content_type_stays_unknown() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/untyped.css";
    remote_fixture(dir.path(), url);
    seed_remote_typed(cache.path(), url, None, b".card { color: #0000ff; }");
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("a browser may apply an untyped response, so its rules stay unknown");
    assert!(
        sheet.reason.contains("content type is not proven"),
        "precise reason: {}",
        sheet.reason
    );
    assert!(
        model
            .diagnostics
            .iter()
            .all(|diagnostic| !(diagnostic.code == "stylesheet-load-failed"
                && diagnostic.message.contains(url))),
        "an untyped response is not a proven failed load: {:#?}",
        model.diagnostics
    );
}

#[test]
fn cached_non_css_remote_stylesheet_is_a_known_failed_load_with_provenance() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/not-css.css";
    remote_fixture(dir.path(), url);
    seed_remote(cache.path(), url, "text/plain", b"not css\n");
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert!(
        cascade
            .unknown_sheets
            .iter()
            .all(|sheet| sheet.href.as_deref() != Some(url)),
        "a response a browser certainly refuses is known to contribute no rules: {:#?}",
        cascade.unknown_sheets
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stylesheet-load-failed"
                && diagnostic.message.contains(url)
                && diagnostic.message.contains("not text/css: text/plain")
        }),
        "the failed load keeps its precise content-type reason: {:#?}",
        model.diagnostics
    );
    let document = model.document_style.as_ref().expect("document style");
    let resource = document
        .remote_resources
        .iter()
        .find(|resource| resource.url == url)
        .expect("non-CSS provenance");
    assert_eq!(resource.content_type.as_deref(), Some("text/plain"));
    assert!(
        document.style_evidence.iter().all(|evidence| {
            evidence
                .unreadable_stylesheets
                .iter()
                .all(|sheet| sheet.href != url)
        }),
        "a known refused load is not incomplete cascade evidence"
    );
}

#[test]
fn cached_remote_import_with_cascade_rules_keeps_the_owner_unknown_and_records_provenance() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("remote cache");
    let url = "https://styles.example.test/owner.css";
    let import = "https://styles.example.test/imported.css";
    remote_fixture(dir.path(), url);
    seed_remote(
        cache.path(),
        url,
        "text/css",
        format!("@import url(\"{import}\");\n.card{{color:#0000ff}}\n").as_bytes(),
    );
    seed_remote(
        cache.path(),
        import,
        "text/css; charset=utf-8",
        b".imported{color:#ff0000}\n",
    );
    remote_env(cache.path(), true);
    let model = extract_fixture(dir.path());
    clear_remote_env();
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    let sheet = cascade
        .unknown_sheets
        .iter()
        .find(|sheet| sheet.href.as_deref() == Some(url))
        .expect("owner unknown sheet");
    assert_eq!(sheet.position, 1);
    assert!(
        sheet.reason.contains("remote @import")
            && sheet.reason.contains(import)
            && sheet.reason.contains("does not place"),
        "precise import-closure gap: {}",
        sheet.reason
    );
    assert!(
        cascade.rules.iter().any(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration
                    .from
                    .location
                    .file
                    .starts_with("remote-stylesheet/")
            })
        }),
        "the owner's readable rules still participate in the cascade"
    );
    let document = model.document_style.as_ref().expect("document style");
    for wanted in [url, import] {
        let resource = document
            .remote_resources
            .iter()
            .find(|resource| resource.url == wanted)
            .unwrap_or_else(|| panic!("missing provenance for {wanted}"));
        assert_eq!(resource.final_url, wanted);
        assert!(
            resource
                .content_type
                .as_deref()
                .is_some_and(|value| value.starts_with("text/css")),
            "{resource:#?}"
        );
        assert_eq!(resource.sha256.len(), 64);
    }
}

#[test]
fn conflicting_document_sets_cannot_select_a_bundle_or_override_explicit_css() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    write(
        root,
        "src/App.tsx",
        r#"import "./source.css"; export default function App() { return <main className="card">Card</main>; }"#,
    );
    write(root, "src/source.css", ".card{color:#ff00ff}");
    let entry = Path::new("src/App.tsx");
    let mut cache = dui_lang_typescript::ParseCache::default();
    let mut watched = || {
        dui_lang_typescript::extract_incremental_watched(root, entry, &mut cache, false)
            .expect("watched extraction")
            .0
    };
    let before = watched();
    assert_eq!(color(&before).from.location.file, "src/source.css");
    let a = ".card{color:#ff0000}";
    let b = ".card{color:#0000ff}";
    write(root, "dist/a.css", a);
    write(root, "dist/b.css", b);
    write(root, "dist/combined.css", &format!("{a}{b}"));
    write(root, "dist/c.css", ".card{color:#00ff00}");
    write(
        root,
        "dist/first.html",
        r#"<!doctype html><link rel="stylesheet" href="/combined.css">"#,
    );
    write(
        root,
        "dist/second.html",
        r#"<!doctype html><link rel="stylesheet" href="/c.css">"#,
    );
    let model = watched();
    assert_eq!(model, extract(root, entry).expect("cold extraction"));
    assert!(model.files.iter().all(|file| file.path != "src/source.css"));
    assert!(
        model
            .diagnostics
            .iter()
            .any(|diag| diag.code == "unproven-built-css-applicability")
    );
    assert!(model.built_css_cascade.is_none());
    assert!(
        !root_element(&model)
            .style
            .iter()
            .any(|decl| matches!(decl.value, V::Color { .. })),
        "{:?}",
        root_element(&model).style
    );
    m::validate(&model).expect("valid ambiguous model");
    let explicit =
        dui_lang_typescript::extract_with_css(root, entry, Some(Path::new("dist/combined.css")))
            .expect("explicit sheet");
    assert_eq!(
        color(&explicit).value,
        V::Color {
            value: "#0000ff".into(),
            css: None
        }
    );
    let rules = &explicit
        .built_css_cascade
        .as_ref()
        .expect("explicit cascade")
        .rules;
    assert_eq!(rules.len(), 2);
    assert!(
        rules
            .iter()
            .all(|rule| rule.declarations[0].from.location.file == "dist/combined.css")
    );
    fs::rename(root.join("dist"), root.join("outside")).expect("remove output from discovery");
    assert_eq!(
        watched(),
        before,
        "no-build imports must return after the build disappears"
    );
}
