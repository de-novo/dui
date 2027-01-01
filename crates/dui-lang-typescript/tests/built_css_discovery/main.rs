//! Built-CSS discovery and cross-file cascade order fixtures.

mod fonts;
mod remote;

use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;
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
fn css_wide_regressions_keep_the_component_and_declaration() {
    use m::StyleProperty as P;
    for (declaration, property) in [
        ("scrollbar-width:initial", P::ScrollbarWidth),
        ("scrollbar-width:unset", P::ScrollbarWidth),
        ("scrollbar-width:revert", P::ScrollbarWidth),
        ("scrollbar-color:initial", P::ScrollbarColor),
        ("accent-color:initial", P::AccentColor),
        ("caret-color:initial", P::CaretColor),
        ("grid-row-start:initial", P::GridRowStart),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        write(
            dir.path(),
            "dist/assets/only.css",
            &format!(".card{{{declaration}}}"),
        );
        let model = extract_fixture(dir.path());
        m::validate(&model).expect(declaration);
        assert!(
            model
                .diagnostics
                .iter()
                .all(|d| d.code != "invalid-component-model"),
            "{declaration}: {:?}",
            model.diagnostics
        );
        let root = root_element(&model);
        let value = &root
            .style
            .iter()
            .find(|d| d.property == property)
            .expect(declaration)
            .value;
        if property == P::GridRowStart {
            assert!(
                matches!(value, V::Keyword { value } if value == "auto"),
                "{value:?}"
            );
        }
    }
}

#[test]
fn css_wide_direct_properties_keep_valid_component_models() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "src/App.tsx",
        r#"export default function App() { return <body className="card">Card</body>; }"#,
    );
    let names = dui_css::properties::direct()
        .map(|(name, _)| name)
        .collect::<std::collections::BTreeSet<_>>();
    assert!(names.contains("grid-row-start"));
    for name in names {
        // The replay cascade omits names outside the pinned browser vocabulary.
        // The static model still records their declarations.
        let accepted = dui_css::supports::known_declaration_property(name);
        // A name may produce multiple declarations. Only direct properties
        // affected by this name are read at this stage of the cascade.
        let affected = dui_css::properties::affected(name);
        let expected: Vec<_> = dui_css::properties::direct()
            .filter(|(css, property)| *css == name && affected.contains(property))
            .map(|(_, property)| property)
            .collect();
        assert!(!expected.is_empty(), "{name}");
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let css = format!(".card{{{name}:{keyword}}}");
            write(dir.path(), "dist/assets/only.css", &css);
            let model = extract(dir.path(), Path::new("src/App.tsx")).expect(&css);
            m::validate(&model).expect(&css);
            assert!(
                model
                    .diagnostics
                    .iter()
                    .all(|d| d.code != "invalid-component-model"),
                "{css}: {:?}",
                model.diagnostics
            );
            let root = root_element(&model);
            assert_eq!(root.tag, "body", "{css}");
            assert_eq!(
                model.built_css_cascade.as_ref().expect(&css).rules.len(),
                usize::from(accepted),
                "{css}"
            );
            for property in &expected {
                let Some(declaration) = root.style.iter().find(|d| d.property == *property) else {
                    panic!("{css}: missing {property:?}");
                };
                if let V::Unresolved { reason, .. } = &declaration.value {
                    assert!(!reason.is_empty(), "{css}: no reason for {property:?}");
                }
            }
        }
    }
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
