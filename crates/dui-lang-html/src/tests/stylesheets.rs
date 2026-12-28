//! Local stylesheets of whole pages.

use super::*;
use crate::{
    extraction::{extract, extract_directory, extract_with_assets},
    inline_style::longhand_text,
};

#[test]
fn inline_sheets_in_one_file_keep_each_source_range_and_its_imports() {
    let dir = tempfile::tempdir().expect("temp");
    let head = "<style>/* empty */</style><style>div { display:none }</style><style>@import 'missing.css';</style>";
    let html = format!("<!doctype html><html><head>{head}</head><body><main></main></body></html>");
    fs::write(dir.path().join("index.html"), &html).expect("html");
    let model = extract_with_assets(dir.path(), Path::new("index.html"))
        .expect("extract")
        .model;
    let document = model.document_style.expect("document style");
    let evidence = document
        .style_evidence
        .iter()
        .find(|entry| entry.screen == "route:/")
        .expect("home");
    let sheets: Vec<_> = evidence
        .readable_stylesheets
        .iter()
        .map(|sheet| {
            let start = sheet.source_start.expect("source start") as usize;
            let end = sheet.source_end.expect("source end") as usize;
            &html[start..end]
        })
        .collect();
    assert_eq!(
        sheets,
        [
            "/* empty */",
            "div { display:none }",
            "@import 'missing.css';"
        ]
    );
    assert!(
        evidence
            .observed
            .contains(&m::StyleEvidenceKind::StylesheetImport)
    );
    assert!(
        evidence
            .unreadable_stylesheets
            .iter()
            .any(|entry| entry.href.ends_with("missing.css"))
    );
}

#[test]
fn links_to_one_resource_keep_their_individual_owners() {
    let dir = tempfile::tempdir().expect("temp");
    let hrefs = [
        "/app.css?v=1",
        "/app.css?v=2",
        "/app.css?v=1",
        "./app.css?v=1",
    ];
    let links: String = hrefs
        .iter()
        .map(|href| format!(r#"<link rel="stylesheet" href="{href}">"#))
        .collect();
    let html =
        format!("<!doctype html><html><head>{links}</head><body><main></main></body></html>");
    fs::write(dir.path().join("index.html"), html).expect("html");
    fs::write(dir.path().join("app.css"), "/* empty */").expect("sheet");
    let model = extract_with_assets(dir.path(), Path::new("index.html"))
        .expect("extract")
        .model;
    let document = model.document_style.expect("document style");
    let evidence = document
        .style_evidence
        .iter()
        .find(|entry| entry.screen == "route:/")
        .expect("home");
    assert!(evidence.unreadable_stylesheets.is_empty());
    let actual: Vec<_> = evidence
        .readable_stylesheets
        .iter()
        .map(|sheet| {
            assert_eq!(sheet.file.as_deref(), Some("app.css"));
            sheet.href.as_deref().expect("original link")
        })
        .collect();
    assert_eq!(actual, hrefs);
}

#[test]
fn static_elements_keep_facts_without_materializing_stylesheet_declarations() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(
        dir.path().join("style.css"),
        ".card { width: 42px; color: #123456; }",
    )
    .expect("css");
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><main class="card" data-kind="hero" style="margin-top: 4px"></main></body></html>"#,
    )
    .expect("html");
    let extraction = extract_with_assets(dir.path(), Path::new("index.html")).expect("extract");
    assert!(
        extraction
            .model
            .built_css_cascade
            .as_ref()
            .is_some_and(|cascade| cascade.rules.iter().any(|rule| rule.selector == ".card")),
        "the shared cascade table keeps the compiled rule"
    );
    let root_node = &extraction
        .model
        .components
        .iter()
        .find(|component| component.id.ends_with("#document"))
        .expect("document")
        .root;
    let element = find_class(root_node, "card").expect("card");
    assert_eq!(class_list(element), ["card"]);
    assert!(element.props.get("data-kind").and_then(literal_str) == Some("hero"));
    assert!(
        element.style.iter().any(
            |declaration| declaration.property == m::StyleProperty::MarginTop
                && declaration.from.syntax == m::StyleSyntax::Inline
        ),
        "inline style attributes stay as inline declarations: {element:#?}"
    );
    assert!(
        !element
            .style
            .iter()
            .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
        "stylesheet winners must come from the shared cascade during expansion: {element:#?}"
    );
    let evidence = &extraction
        .model
        .document_style
        .as_ref()
        .expect("document style")
        .style_evidence;
    assert!(
        evidence.iter().any(|entry| entry.screen == "route:/"
            && entry
                .observed
                .contains(&m::StyleEvidenceKind::ClassAttribute)
            && entry
                .observed
                .contains(&m::StyleEvidenceKind::StyleAttribute)
            && entry
                .observed
                .contains(&m::StyleEvidenceKind::StylesheetLink)
            && entry.unreadable_stylesheets.is_empty()),
        "static extraction records the style-bearing input it read: {evidence:#?}"
    );
}

#[test]
fn unreadable_linked_stylesheet_is_screen_level_incomplete_evidence() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    // SAFETY: this test restores the variable before returning.
    unsafe { std::env::set_var("DUI_OFFLINE", "1") };
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="https://cdn.example.test/site.css"></head><body><main class="card">Hello</main></body></html>"#,
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    unsafe { std::env::remove_var("DUI_OFFLINE") };
    let evidence = &model
        .document_style
        .as_ref()
        .expect("document style")
        .style_evidence;
    let entry = evidence
        .iter()
        .find(|entry| entry.screen == "route:/")
        .expect("entry evidence");
    assert!(
        entry
            .observed
            .contains(&m::StyleEvidenceKind::StylesheetLink)
            && entry
                .observed
                .contains(&m::StyleEvidenceKind::ClassAttribute),
        "{entry:#?}"
    );
    assert_eq!(entry.unreadable_stylesheets.len(), 1);
    assert_eq!(
        entry.unreadable_stylesheets[0].href,
        "https://cdn.example.test/site.css"
    );
    assert!(
        entry.unreadable_stylesheets[0].reason.contains("offline"),
        "{entry:#?}"
    );
}

#[test]
fn unreadable_linked_stylesheet_is_a_positioned_unknown_cascade_sheet() {
    let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
    let dir = tempfile::tempdir().expect("temp");
    // SAFETY: this test restores the variable before returning.
    unsafe { std::env::set_var("DUI_OFFLINE", "1") };
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="https://cdn.example.test/site.css"><link rel="stylesheet" href="./style.css"></head><body><main class="card">Hello</main></body></html>"#,
    )
    .expect("html");
    fs::write(dir.path().join("style.css"), ".card { width: 42px; }").expect("css");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    unsafe { std::env::remove_var("DUI_OFFLINE") };
    let cascade = model.built_css_cascade.as_ref().expect("cascade");
    assert_eq!(cascade.unknown_sheets.len(), 1, "{cascade:#?}");
    assert_eq!(cascade.unknown_sheets[0].position, 0);
    assert_eq!(
        cascade.unknown_sheets[0].href.as_deref(),
        Some("https://cdn.example.test/site.css")
    );
    assert!(
        cascade.unknown_sheets[0]
            .reason
            .contains("offline: the remote resource cache has no copy"),
        "{:#?}",
        cascade.unknown_sheets[0]
    );
}

#[test]
fn initial_linked_stylesheets_do_not_consume_the_imported_sheet_bound() {
    let dir = tempfile::tempdir().expect("temp");
    let mut head = String::new();
    for index in 0..33 {
        let name = format!("sheet-{index}.css");
        fs::write(dir.path().join(&name), ".card{color:#0000ff}").expect("css");
        head.push_str(&format!(r#"<link rel="stylesheet" href="./{name}">"#));
    }
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!doctype html><html><head>{head}</head><body><main class="card">Mark</main></body></html>"#
        ),
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    assert!(
        !model.diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("stylesheet nesting exceeds the bounded font scan")),
        "initial linked sheets must not hit the imported-sheet bound: {:?}",
        model.diagnostics
    );
}

#[test]
fn local_imports_are_scanned_and_recorded_deterministically() {
    let dir = tempfile::tempdir().expect("temp");
    fs::create_dir(dir.path().join("fonts")).expect("dir");
    fs::write(dir.path().join("fonts/a.woff2"), font_bytes()).expect("a");
    let mut other = font_bytes();
    other.push(9);
    fs::write(dir.path().join("fonts/b.woff2"), other).expect("b");
    fs::write(
        dir.path().join("extra.css"),
        r#"@font-face { font-family: "Second"; src: url("./fonts/b.woff2") format("woff2"); font-style: italic; }"#,
    )
    .expect("extra");
    write_font_page(
        dir.path(),
        r#"@import "./extra.css";
@font-face { font-family: "First"; src: url("./fonts/a.woff2") format("woff2"); font-weight: 700; }
html { color: black; }
"#,
    );
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    let document = model.document_style.clone().expect("document");
    let mut families: Vec<_> = document
        .font_faces
        .iter()
        .map(|face| face.family.as_str())
        .collect();
    families.sort();
    assert_eq!(families, ["First", "Second"]);
    let style = model
        .files
        .iter()
        .find(|file| file.path == "style.css")
        .expect("style");
    assert_eq!(style.imports, vec!["extra.css"]);
    assert!(model.files.iter().any(|file| file.path == "extra.css"));
    let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
    assert_eq!(model, again);
}

#[test]
fn compiles_an_independent_layered_stylesheet() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fs::write(
        root.join("style.css"),
        r#"@layer base, theme;
@layer theme {
  :root { --pad: 0.5rem; --ink: oklch(40% 0.08 250); --canvas: oklch(62% 0.12 150); }
  .docs-canvas { background-color: var(--canvas); color: var(--ink); min-height: 100dvh; letter-spacing: 9px; }
  .cluster { place-items: center; }
}
@layer base {
  :root { --pad: 9rem; --ink: #ffffff; --canvas: #ff00aa; }
  .docs-canvas { background-color: #ffffff; color: #000000; letter-spacing: 3px !important; }
}
.docs-canvas { color: #abcdef; letter-spacing: 1px !important; }
.measure { padding-inline: calc(var(--pad) * 3) 22px; border-style: dashed; }
.inset-\(--pad\) { min-height: var(--pad); border-top-style: solid; }
"#,
    )
    .expect("css");
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><main class="docs-canvas cluster"><div class="measure"></div><div class="inset-(--pad)"></div></main></body>"#,
    )
    .expect("html");
    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    let cascade = extraction
        .model
        .built_css_cascade
        .as_ref()
        .expect("shared cascade");
    assert!(
        cascade
            .rules
            .iter()
            .any(|rule| rule.selector == ".docs-canvas")
    );
    assert!(cascade.rules.iter().any(|rule| {
        rule.declarations
            .iter()
            .any(|declaration| declaration.css_property == "--pad")
    }));
    let root_node = &extraction
        .model
        .components
        .iter()
        .find(|component| component.id.ends_with("#document"))
        .expect("document")
        .root;
    for (selector, properties) in [
        (
            ".docs-canvas",
            vec!["background-color", "color", "min-height"],
        ),
        (".cluster", vec!["place-items"]),
        (
            ".measure",
            vec![
                "padding-inline-start",
                "padding-inline-end",
                "border-top-style",
            ],
        ),
        (".inset-\\(--pad\\)", vec!["min-height", "border-top-style"]),
    ] {
        for property in properties {
            assert!(
                cascade_has_css_property(cascade, selector, property),
                "missing shared cascade evidence for {selector} {property}"
            );
        }
    }
    for class in ["docs-canvas", "measure", "inset-(--pad)"] {
        let element = find_class(root_node, class).expect(class);
        assert!(
            !element
                .style
                .iter()
                .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
            "{class} must not materialize per-element stylesheet declarations: {element:#?}"
        );
    }
    m::validate(&extraction.model).expect("synthetic model");
}

#[test]
fn preserves_link_order_across_two_public_stylesheets() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fs::write(
        root.join("z-notes.css"),
        r#"@layer ink { .note { color: #111111; } }
@layer tools { .chip { background-color: #111111; } }
.banner { background-color: #111111; }
"#,
    )
    .expect("first sheet");
    fs::write(
        root.join("a-notes.css"),
        r#"@layer ink { .note { color: #2255aa; } }
@layer base { .chip { background-color: #2255aa; } }
.banner { background-color: #2255aa; }
"#,
    )
    .expect("second sheet");
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><html><head>
<link rel="stylesheet" href="./z-notes.css">
<style>.inline-order { color: #111111; }</style>
<link rel="stylesheet" href="./a-notes.css">
<style>.inline-order { color: #2255aa; }</style>
</head><body><p class="note"></p><p class="chip"></p><p class="banner"></p><p class="inline-order"></p></body>"#,
    )
    .expect("html");
    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    let cascade = extraction
        .model
        .built_css_cascade
        .as_ref()
        .expect("shared cascade");
    let order_of = |selector: &str, raw: &str| {
        cascade
            .rules
            .iter()
            .filter(|rule| rule.selector == selector)
            .find(|rule| {
                rule.declarations.iter().any(|declaration| {
                    declaration
                        .longhands
                        .iter()
                        .any(|longhand| longhand_text(&longhand.value) == raw)
                })
            })
            .map(|rule| rule.source_order)
            .unwrap_or_else(|| panic!("missing {selector} {raw}"))
    };
    assert!(order_of(".note", "#111111") < order_of(".note", "#2255aa"));
    assert!(order_of(".inline-order", "#111111") < order_of(".inline-order", "#2255aa"));
    let root_node = &extraction
        .model
        .components
        .iter()
        .find(|component| component.id.ends_with("#document"))
        .expect("document")
        .root;
    for (selector, property) in [
        (".note", "color"),
        (".chip", "background-color"),
        (".banner", "background-color"),
        (".inline-order", "color"),
    ] {
        assert!(
            cascade_has_css_property(cascade, selector, property),
            "missing shared cascade evidence for {selector} {property}"
        );
    }
    for class in ["note", "chip", "banner", "inline-order"] {
        let element = find_class(root_node, class).expect(class);
        assert!(
            !element
                .style
                .iter()
                .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
            "{class} must not materialize per-element stylesheet declarations: {element:#?}"
        );
    }
    m::validate(&extraction.model).expect("model");
}

#[test]
fn incomplete_html_tail_marks_style_evidence_incomplete_document() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(dir.path().join("style.css"), "body { line-height: 24px; }").expect("css");
    fs::write(
        dir.path().join("index.html"),
        concat!(
            "<!doctype html><html><head><link rel=\"stylesheet\" href=\"./style.css\"></head>",
            "<body><div id=\"app\">ok</div><section class=\"truncated"
        ),
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "html-parse-recovered"),
        "truncated tail must emit html-parse-recovered diagnostic: {:#?}",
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
                .contains(&m::StyleEvidenceKind::IncompleteDocument)),
        "unparseable tail must mark document style evidence incomplete: {evidence:#?}"
    );
}

fn unread(model: &m::SourceModel) -> Vec<(String, String)> {
    let document = model.document_style.as_ref().expect("document style");
    document.style_evidence[0]
        .unreadable_stylesheets
        .iter()
        .map(|sheet| (sheet.href.clone(), sheet.reason.clone()))
        .collect()
}

#[test]
fn an_import_that_was_not_read_is_an_unread_sheet_and_not_a_file() {
    let dir = tempfile::tempdir().expect("temp");
    let html = r#"<!doctype html><link rel="stylesheet" href="a.css"><p class="x">Text</p>"#;
    fs::write(dir.path().join("index.html"), html).expect("html");
    fs::write(
        dir.path().join("a.css"),
        r#"@import "missing.css"; @import "bytes.css"; @import "a.css"; @import "b.css"; .x{color:red}"#,
    )
    .expect("a");
    fs::write(dir.path().join("b.css"), ".x{color:blue}").expect("b");
    fs::write(dir.path().join("bytes.css"), b".x{}\xff").expect("bytes");
    let model = extract(dir.path(), Path::new("index.html")).expect("the site is mapped");
    let sheet = model
        .files
        .iter()
        .find(|file| file.path == "a.css")
        .expect("a.css");
    assert_eq!(sheet.imports, ["b.css"]);
    let unread = unread(&model);
    assert_eq!(
        unread,
        [
            (
                "missing.css".to_owned(),
                "stylesheet is unavailable inside the served document root".to_owned()
            ),
            ("bytes.css".to_owned(), "stylesheet is not UTF-8".to_owned()),
        ]
    );
}

#[test]
fn a_stylesheet_with_a_scheme_that_is_not_fetched_is_an_unread_sheet() {
    let dir = tempfile::tempdir().expect("temp");
    let href = "ftp://styles.example.test/a.css";
    fs::write(
        dir.path().join("index.html"),
        format!(
            r#"<!doctype html><html><head><title>Home</title><link rel="stylesheet" href="{href}"></head><body><p>Text</p></body></html>"#
        ),
    )
    .expect("html");
    let reason = "stylesheets are fetched over HTTP and HTTPS only";
    for model in [
        extract(dir.path(), Path::new("index.html")).expect("the site is mapped"),
        extract_directory(dir.path(), Path::new("."))
            .expect("the directory is mapped")
            .model,
    ] {
        assert_eq!(unread(&model), [(href.to_owned(), reason.to_owned())]);
        let document = model.document_style.expect("document style");
        assert!(document.external_stylesheets.is_empty());
        let sheets = model.built_css_cascade.expect("cascade").unknown_sheets;
        assert_eq!(sheets[0].href.as_deref(), Some(href));
        assert_eq!(sheets[0].reason, reason);
    }
}

#[test]
fn a_link_relation_is_read_without_regard_to_case() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(dir.path().join("a.css"), "p{color:red}").expect("css");
    fs::write(
        dir.path().join("index.html"),
        r#"<!doctype html><link rel="StyleSheet" href="a.css"><p>Text</p>"#,
    )
    .expect("html");
    let model = extract(dir.path(), Path::new("index.html")).expect("extract");
    let page = model
        .files
        .iter()
        .find(|file| file.path == "index.html")
        .expect("page");
    assert_eq!(page.imports, ["a.css"]);
}

#[test]
fn media_comparisons_survive_html_extraction_with_their_original_queries() {
    let dir = tempfile::tempdir().expect("temp");
    let queries = [
        "(292.5pt >= width)",
        "(291.75pt < width <= 292.50975pt)",
        "(633.75pt > height > 633pt)",
        "(292.50975pt = width)",
        "(-1pt < width <= 293.25pt)",
        "(min-width:293.25pt) and (min-width:291.75pt)",
        "(min-height:calc(633pt + 1px))",
        "(292.5pt < width > 300pt)",
    ];
    let mut html = String::from("<!doctype html><style>main{margin:0}");
    for query in queries {
        html.push_str(&format!("@media{query}{{main{{margin-left:30px}}}}"));
    }
    html.push_str("section{display:block}</style><main><section></section></main>");
    fs::write(dir.path().join("index.html"), html).expect("write page");
    let model = extract_with_assets(dir.path(), Path::new("index.html"))
        .expect("extract")
        .model;
    m::validate(&model).expect("valid bounds");
    let rules = model.built_css_cascade.expect("cascade").rules;
    assert_eq!(rules.len(), queries.len() + 2);
    assert!(rules[0].when.is_empty());
    for (index, query) in queries.into_iter().enumerate() {
        let rule = &rules[index + 1];
        assert_eq!(rule.selector, "main");
        assert_eq!(rule.when.len(), 1, "{query}");
        let gate = &rule.when[0];
        assert_eq!(gate.query, query);
        assert_eq!(
            gate.unsupported.is_empty(),
            index + 1 < queries.len(),
            "{query}"
        );
    }
    let last = rules.last().expect("following rule");
    assert_eq!(last.selector, "section");
    assert!(last.when.is_empty());
}
