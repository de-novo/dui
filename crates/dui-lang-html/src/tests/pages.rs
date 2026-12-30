//! Links, images, dialogs and markup of whole pages.

use super::*;
use crate::{
    dom::parse_html,
    extraction::{extract_with_assets, extract_with_assets_in_root},
};
use std::collections::BTreeMap;

#[test]
fn preserves_entities_and_inline_boundaries() {
    let dom = parse_html(
        "index.html",
        "<td>CLI &amp; <b>MCP</b> <i>Reference</i>&copy;&#x21; &amp;lt;</td>".into(),
    )
    .expect("parse");
    let text: String = dom
        .nodes
        .iter()
        .filter_map(|node| node.text.as_deref())
        .collect();
    assert_eq!(text, "CLI & MCP Reference©! &lt;");
}

#[test]
fn extracts_links_tables_images_and_dialogs() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fs::create_dir_all(root.join("assets")).expect("assets");
    fs::write(
        root.join("assets/pixel.png"),
        b"\x89PNG\r\n\x1a\n0123456789",
    )
    .expect("png");
    fs::write(
        root.join("style.css"),
        ":root{--bg:#000}body{margin:0;background-color:var(--bg)}table{border-collapse:collapse}.card{display:flex;gap:8px}@media (max-width: 600px){.card{flex-direction:column}}",
    )
    .expect("css");
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><html data-theme="dark"><head><link rel="stylesheet" href="./style.css"><title>Home</title></head><body><nav><a href="./about.html">About</a></nav><main class="card"><h1>Hello</h1><img src="./assets/pixel.png" alt="Pixel"><table><thead><tr><th>Name</th></tr></thead><tbody><tr><td>One</td></tr></tbody></table><button aria-controls="info">Open</button><dialog id="info" aria-label="Info"><p>Details</p></dialog></main></body></html>"#,
    )
    .expect("html");
    fs::write(
        root.join("about.html"),
        "<!doctype html><title>About</title><body><a href=\"./\">Home</a></body>",
    )
    .expect("about");
    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    assert!(
        extraction
            .model
            .screens
            .iter()
            .any(|s| s.route.as_deref() == Some("/"))
    );
    assert!(
        extraction
            .model
            .screens
            .iter()
            .any(|s| s.route.as_deref() == Some("/about.html"))
    );
    assert!(
        extraction
            .model
            .screens
            .iter()
            .any(|s| s.route.as_deref() == Some("/#overlay:info"))
    );
    assert!(
        extraction
            .model
            .edges
            .iter()
            .any(|e| e.kind == m::EdgeKind::Present)
    );
    assert_eq!(extraction.assets.len(), 1);
    let json = extraction.model.to_json().expect("json");
    assert!(json.contains("\"table\""));
    assert!(json.contains("assetSrc"));
}

#[test]
fn an_open_dialog_is_shown_on_its_page_and_a_closed_one_is_a_screen_of_its_own() {
    let temp = tempfile::tempdir().expect("tempdir");
    fs::write(
        temp.path().join("index.html"),
        r#"<!doctype html><title>Home</title><body><dialog id="shown" open>One</dialog><dialog id="hidden">Two</dialog></body>"#,
    )
    .expect("html");
    let extraction = extract_with_assets(temp.path(), Path::new("index.html")).expect("extract");
    let model = &extraction.model;
    let routes = model.screens.iter().filter_map(|s| s.route.as_deref());
    assert_eq!(routes.collect::<Vec<_>>(), ["/", "/#overlay:hidden"]);
    let page = model
        .components
        .iter()
        .find(|c| c.id.ends_with("#document"));
    let page = serde_json::to_string(page.expect("page")).expect("json");
    assert!(page.contains("One"));
    assert!(!page.contains("Two"));
}

#[test]
fn records_shared_evidence_for_modern_css_inline_styles_and_images() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fs::create_dir_all(root.join("assets")).expect("assets");
    fs::write(
        root.join("assets/pixel.png"),
        b"\x89PNG\r\n\x1a\n0123456789",
    )
    .expect("png");
    fs::write(
        root.join("style.css"),
        r#":root { --pad: clamp(8px, 2vw, 24px); --mix: color-mix(in srgb, #ff0000 50%, transparent); }
.evidence { display: grid; gap: min(8px, 1rem); grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); grid-template-rows: minmax(20px, 1fr); grid-auto-flow: column; grid-auto-columns: 24px 1fr; grid-auto-rows: auto; padding-inline-start: var(--pad); margin-block: 4px; background: var(--mix); }
"#,
    )
    .expect("css");
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"><style>.evidence { border-width: calc(1px + 1px); }</style></head><body><main class="evidence" style="width: calc(100% - 2rem); color: var(--mix)"><img src="./assets/pixel.png" alt="Pixel"></main></body></html>"#,
    )
    .expect("html");
    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    let root_node = &extraction
        .model
        .components
        .iter()
        .find(|component| component.id.ends_with("#document"))
        .expect("document")
        .root;
    let element = find_class(root_node, "evidence").expect("evidence");
    let cascade = extraction
        .model
        .built_css_cascade
        .as_ref()
        .expect("shared cascade");
    for property in [
        "display",
        "row-gap",
        "column-gap",
        "grid-template-columns",
        "grid-auto-flow",
        "grid-auto-columns",
        "grid-auto-rows",
        "padding-inline-start",
        "margin-top",
        "margin-bottom",
        "border-top-width",
    ] {
        assert!(
            cascade_has_css_property(cascade, ".evidence", property),
            "missing shared cascade evidence for .evidence {property}"
        );
    }
    assert!(
        !element
            .style
            .iter()
            .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
        "evidence must not materialize per-element stylesheet declarations: {element:#?}"
    );
    assert!(element.style.iter().any(|declaration| {
        declaration.property == m::StyleProperty::Width
            && declaration.from.syntax == m::StyleSyntax::Inline
    }));
    assert!(element.style.iter().any(|declaration| {
        declaration.property == m::StyleProperty::Color
            && declaration.from.syntax == m::StyleSyntax::Inline
    }));
    assert_eq!(extraction.assets.len(), 1);
    assert!(cascade.rules.iter().any(|rule| {
        rule.declarations.iter().any(|declaration| {
            declaration
                .longhands
                .iter()
                .any(|longhand| matches!(longhand.value, m::StyleValue::Tracks { .. }))
        })
    }));
    m::validate(&extraction.model).expect("model");
}

#[test]
fn extracts_subdir_site_root_with_reciprocal_leading_slash_links_and_project_relative_paths() {
    let temp = tempfile::tempdir().expect("tempdir");
    let project = temp.path();
    let renderer = project.join("out/renderer");
    fs::create_dir_all(renderer.join("assets")).expect("renderer dirs");
    fs::write(
        renderer.join("assets/pixel.png"),
        b"\x89PNG\r\n\x1a\n0123456789",
    )
    .expect("png");
    fs::write(
        renderer.join("index.html"),
        r#"<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Electron Desktop</title></head>
  <body>
    <h1>Workspace Studio</h1>
    <img src="/assets/pixel.png" alt="Logo" />
    <nav>
      <a href="/preferences.html">Preferences</a>
      <a href="/missing.html">Missing</a>
    </nav>
    <script>
      const link = document.createElement("a");
      link.href = "/script-only.html";
      document.body.append(link);
    </script>
  </body>
</html>"#,
    )
    .expect("index");
    fs::write(
        renderer.join("preferences.html"),
        r#"<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Preferences</title></head>
  <body>
    <h1>Desktop Preferences</h1>
    <a href="/">Back to Workspace</a>
  </body>
</html>"#,
    )
    .expect("preferences");
    fs::write(
        renderer.join("script-only.html"),
        "<!doctype html><html><body><h1>Runtime Only</h1></body></html>",
    )
    .expect("script-only");

    let extraction =
        extract_with_assets_in_root(project, Path::new("out/renderer"), Path::new("index.html"))
            .expect("extract in renderer root");
    let routes: Vec<Option<&str>> = extraction
        .model
        .screens
        .iter()
        .map(|screen| screen.route.as_deref())
        .collect();
    assert_eq!(routes, vec![Some("/"), Some("/preferences.html")]);
    let files: Vec<&str> = extraction
        .model
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(
        files,
        vec!["out/renderer/index.html", "out/renderer/preferences.html"]
    );
    assert_eq!(extraction.assets.len(), 1);
    assert_eq!(extraction.assets[0].path, "out/renderer/assets/pixel.png");

    let by_id: BTreeMap<_, _> = extraction
        .model
        .edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    let mut resolved = Vec::new();
    let mut unresolved = Vec::new();
    for relation in extraction.model.screen_edges() {
        let edge = by_id[relation.edge.as_str()];
        match &edge.to {
            m::EdgeTarget::Screen { screen } => {
                resolved.push((relation.from, screen.clone()));
            }
            m::EdgeTarget::Route { route } => {
                unresolved.push((relation.from, route.clone()));
            }
            m::EdgeTarget::Opaque { .. } => {}
        }
    }
    resolved.sort();
    assert_eq!(
        resolved,
        vec![
            ("route:/".into(), "route:/preferences.html".into()),
            ("route:/preferences.html".into(), "route:/".into()),
        ]
    );
    assert_eq!(unresolved, vec![("route:/".into(), "/missing.html".into())]);

    let outside = tempfile::tempdir().expect("outside");
    fs::write(outside.path().join("index.html"), "<h1>Outside</h1>").expect("outside index");
    assert!(extract_with_assets_in_root(project, outside.path(), Path::new("index.html")).is_err());
}

#[test]
fn parses_bare_gt_ampersand_and_inline_svg_sprites_completely() {
    let dir = tempfile::tempdir().expect("temp");
    fs::write(dir.path().join("style.css"), "body { line-height: 24px; }").expect("css");
    fs::write(
        dir.path().join("index.html"),
        concat!(
            "<!doctype html><html lang=\"en\"><head>",
            "<meta charset=\"UTF-8\" />",
            "<title>Docs & Reference</title>",
            "<link rel=\"preload\" href=\"/data.json\" as=\"fetch\" crossorigin=\"\">",
            "<link rel=\"stylesheet\" crossorigin href=\"./style.css\">",
            "</head><body class=\"shell\">",
            "<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"display: none;\">",
            "<defs><symbol id=\"glyph\" viewBox=\"0 0 24 24\"><path d=\"M0 0\" fill=\"#fff\"/></symbol></defs>",
            "</svg>",
            "<pre><code><span>&lt;div</span><span>></span><span>/></span></code></pre>",
            "<p>Free & open source</p>",
            "<template><div class=\"inert\">template</div></template>",
            "</body></html>"
        ),
    )
    .expect("html");
    let extraction = extract_with_assets(dir.path(), Path::new("index.html")).expect("extract");
    assert!(
        !extraction
            .model
            .diagnostics
            .iter()
            .any(|d| d.code == "html-parse-recovered"),
        "valid HTML constructs must parse cleanly: {:#?}",
        extraction.model.diagnostics
    );
    assert_eq!(extraction.model.screens[0].name, "Docs & Reference");
    assert!(
        extraction
            .model
            .built_css_cascade
            .as_ref()
            .is_some_and(|c| !c.rules.is_empty()),
        "stylesheet link must be extracted into the shared cascade"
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
            .contains(&m::StyleEvidenceKind::IncompleteDocument)),
        "clean parse must not mark document incomplete: {evidence:#?}"
    );
}

/// Whether the styles of a page with `head` and `body` can be decided, and what it reports.
fn recovered(head: &str, body: &str) -> (bool, Vec<String>) {
    let dir = tempfile::tempdir().expect("temp");
    let html = format!(
        "<!doctype html><html lang=en><head><title>Orders</title><style>.card {{ padding: 24px }}</style>{head}</head><body>{body}</body></html>"
    );
    fs::write(dir.path().join("index.html"), html).expect("html");
    let extraction = extract_with_assets(dir.path(), Path::new("index.html")).expect("extract");
    let style = extraction.model.document_style.as_ref();
    let evidence = &style.expect("document style").style_evidence;
    let incomplete = m::StyleEvidenceKind::IncompleteDocument;
    let messages = extraction.model.diagnostics.iter();
    let messages = messages.filter(|one| one.code == "html-parse-recovered");
    (
        !evidence
            .iter()
            .any(|one| one.observed.contains(&incomplete)),
        messages.map(|one| one.message.clone()).collect(),
    )
}

#[test]
fn a_page_keeps_its_styles_when_the_tag_in_error_has_no_effect() {
    let ignored = "index.html: a tag that has no effect at its place was ignored";
    let card = "<div class=card>Orders</div>";
    for (head, body) in [
        ("", "<div class=card>Orders</span></div>"),
        (
            "<template><html><head></head><body><p>x</p></body></html></template>",
            card,
        ),
    ] {
        let expected = (true, vec![ignored.to_owned()]);
        assert_eq!(recovered(head, body), expected, "{head} {body}");
    }
    assert_eq!(recovered("", card), (true, Vec::new()));
    // The standard moves the text out of the table.
    let (is_complete, messages) = recovered("", "<table class=card>Orders</table>");
    assert!(!is_complete, "{messages:?}");
    assert_eq!(messages.len(), 1, "{messages:?}");
}

#[test]
fn a_page_keeps_its_styles_when_a_start_tag_ends_open_elements() {
    let ended = "index.html: a start tag ended the open elements that cannot hold it";
    for body in [
        "<p><span>Orders<div class=card>3</div>",
        "<table><tr><td><div class=card>a<td>b</table>",
    ] {
        let expected = (true, vec![ended.to_owned()]);
        assert_eq!(recovered("", body), expected, "{body}");
    }
    // The bold text opens again in the card.
    let (is_complete, messages) = recovered("", "<p><b>Orders<div class=card>3</div>");
    assert!(!is_complete, "{messages:?}");
    assert_eq!(messages.len(), 1, "{messages:?}");
}

#[test]
fn static_model_preserves_svg_foreign_attribute_case() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/html-svg-attrs")
        .canonicalize()
        .expect("fixture directory");
    let extraction = extract_with_assets(&fixture, Path::new("index.html")).expect("extract");
    assert!(
        !extraction
            .model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "html-parse-recovered"),
        "neutral SVG fixture must parse cleanly: {:#?}",
        extraction.model.diagnostics
    );
    let component = extraction
        .model
        .components
        .iter()
        .find(|component| component.id == "index.html#document")
        .expect("document");
    let svg = find_tag(&component.root, "svg").expect("svg");
    assert_eq!(
        svg.props.get("viewBox").and_then(literal_str),
        Some("0 0 24 24")
    );
    assert_eq!(
        svg.props.get("preserveAspectRatio").and_then(literal_str),
        Some("xMidYMid meet")
    );
    assert!(!svg.props.contains_key("viewbox"));
    assert_eq!(
        svg.props.get("xmlns").and_then(literal_str),
        Some("http://www.w3.org/2000/svg")
    );
    assert_eq!(
        svg.props.get("xmlns:xlink").and_then(literal_str),
        Some("http://www.w3.org/1999/xlink")
    );
    let gradient = find_tag(&component.root, "linearGradient").expect("linear gradient");
    assert_eq!(
        gradient.props.get("gradientUnits").and_then(literal_str),
        Some("userSpaceOnUse")
    );
    assert_eq!(
        gradient.props.get("xlink:href").and_then(literal_str),
        Some("#base")
    );
    assert_eq!(
        gradient.props.get("xml:space").and_then(literal_str),
        Some("preserve")
    );
}

#[test]
fn local_image_assets_resolve_positive_and_keep_missing_external_corrupt_and_unproven_honest() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join("assets")).expect("assets");
    fs::write(root.join("assets/logo.png"), b"\x89PNG\r\n\x1a\nlogo-bytes").expect("logo.png");
    fs::write(
        root.join("assets/swapped.png"),
        b"\x89PNG\r\n\x1a\nswapped-bytes",
    )
    .expect("swapped.png");
    fs::write(root.join("assets/corrupt.png"), b"not a png file").expect("corrupt.png");
    fs::write(
        root.join("swap.js"),
        concat!(
            "document.querySelector('#swapped').src = './assets/swapped.png';",
            "document.querySelector('#removed').removeAttribute('src');",
            "document.querySelector('#unproven').src = location.href;"
        ),
    )
    .expect("swap.js");
    fs::write(
        root.join("index.html"),
        concat!(
            "<!doctype html><html><head><title>Images</title><script src=\"./swap.js\" defer></script></head><body>",
            "<img id=\"rel\" src=\"assets/logo.png\" alt=\"Relative\">",
            "<img id=\"dot\" src=\"./assets/logo.png\" alt=\"DotRelative\">",
            "<img id=\"swapped\" src=\"./assets/logo.png\" alt=\"Swapped\">",
            "<img id=\"missing\" src=\"./assets/missing.png\" alt=\"Missing\">",
            "<img id=\"escape\" src=\"../outside.png\" alt=\"Escape\">",
            "<img id=\"external\" src=\"https://example.com/pic.png\" alt=\"External\">",
            "<img id=\"data\" src=\"data:image/png;base64,AAAA\" alt=\"Data\">",
            "<img id=\"corrupt\" src=\"./assets/corrupt.png\" alt=\"Corrupt\">",
            "<img id=\"removed\" src=\"./assets/logo.png\" alt=\"Removed\">",
            "<img id=\"unproven\" src=\"./assets/logo.png\" alt=\"Unproven\">",
            "</body></html>"
        ),
    )
    .expect("index.html");

    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    m::validate(&extraction.model).expect("valid model");
    let component = extraction
        .model
        .components
        .iter()
        .find(|component| component.id == "index.html#document")
        .expect("document");

    let rel = find_element_by_id(&component.root, "rel").expect("rel");
    let dot = find_element_by_id(&component.root, "dot").expect("dot");
    let swapped = find_element_by_id(&component.root, "swapped").expect("swapped");
    let rel_asset = rel
        .props
        .get("assetSrc")
        .and_then(literal_str)
        .expect("rel assetSrc");
    assert!(rel_asset.starts_with("asset-") && rel_asset.ends_with(".png"));
    assert_eq!(
        dot.props.get("assetSrc").and_then(literal_str),
        Some(rel_asset)
    );
    let swapped_asset = swapped
        .props
        .get("assetSrc")
        .and_then(literal_str)
        .expect("swapped assetSrc");
    assert_ne!(swapped_asset, rel_asset);
    let asset_paths: Vec<&str> = extraction
        .assets
        .iter()
        .map(|asset| asset.path.as_str())
        .collect();
    assert_eq!(asset_paths, vec!["assets/logo.png", "assets/swapped.png"]);

    for id in [
        "missing", "escape", "external", "data", "corrupt", "removed", "unproven",
    ] {
        let img = find_element_by_id(&component.root, id).expect(id);
        assert!(
            !img.props.contains_key("assetSrc"),
            "image `{id}` must not fabricate assetSrc: {:#?}",
            img.props
        );
    }
    assert!(
        extraction
            .model
            .diagnostics
            .iter()
            .any(|d| d.code == "missing-image")
    );
    assert!(
        extraction
            .model
            .diagnostics
            .iter()
            .any(|d| d.code == "invalid-image")
    );
}

#[test]
fn static_site_extracts_modern_css_local_assets_and_proven_classes_deterministically() {
    let site = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../site/public")
        .canonicalize()
        .expect("site directory");
    let first = extract_with_assets(&site, Path::new("showcase.html")).expect("first extract");
    let second = extract_with_assets(&site, Path::new("showcase.html")).expect("second extract");
    m::validate(&first.model).expect("valid site source model");
    assert_eq!(
        serde_json::to_vec(&first.model).expect("first json"),
        serde_json::to_vec(&second.model).expect("second json"),
        "site extraction must be deterministic"
    );
    assert!(
        first.model.diagnostics.is_empty(),
        "site extraction must have zero diagnostics: {:#?}",
        first.model.diagnostics
    );
    let evidence = &first
        .model
        .document_style
        .as_ref()
        .expect("document style")
        .style_evidence;
    assert!(
        evidence.iter().all(|entry| !entry
            .observed
            .contains(&m::StyleEvidenceKind::UnprovenScript)),
        "site scripts must not mark static screens unproven: {evidence:#?}"
    );
    let cascade = first
        .model
        .built_css_cascade
        .as_ref()
        .expect("site built css cascade");
    assert!(cascade_has_css_property(cascade, ".wrap", "max-width"));
    assert!(cascade_has_css_property(cascade, ".wrap", "padding-inline"));
    assert!(cascade_has_css_property(
        cascade,
        ".grid-3",
        "grid-template-columns"
    ));
    assert!(cascade_has_css_property(cascade, ".grid-3", "gap"));
    assert!(cascade_has_css_property(cascade, ".eyebrow", "width"));
    assert!(cascade_has_css_property(
        cascade,
        ".site-header",
        "background"
    ));

    let index = first
        .model
        .components
        .iter()
        .find(|component| component.id == "showcase.html#document")
        .expect("showcase document");
    fn collect_stats(
        node: &m::Node,
        lit_classes: &mut usize,
        opaque_classes: &mut usize,
        imgs: &mut usize,
        asset_imgs: &mut usize,
        opaque_hrefs: &mut usize,
    ) {
        let m::Node::Element(element) = node else {
            return;
        };
        match element.props.get("class") {
            Some(m::Expr::Literal { .. }) => *lit_classes += 1,
            Some(m::Expr::Opaque { .. }) => *opaque_classes += 1,
            _ => {}
        }
        if element.tag == "img" {
            *imgs += 1;
            if element
                .props
                .get("assetSrc")
                .and_then(literal_str)
                .is_some_and(|asset| asset.starts_with("asset-"))
            {
                *asset_imgs += 1;
            }
        }
        if element.tag == "a" && matches!(element.props.get("href"), Some(m::Expr::Opaque { .. })) {
            *opaque_hrefs += 1;
        }
        for child in &element.children {
            collect_stats(
                child,
                lit_classes,
                opaque_classes,
                imgs,
                asset_imgs,
                opaque_hrefs,
            );
        }
    }
    let (mut lit_classes, mut opaque_classes, mut imgs, mut asset_imgs, mut opaque_hrefs) =
        (0, 0, 0, 0, 0);
    collect_stats(
        &index.root,
        &mut lit_classes,
        &mut opaque_classes,
        &mut imgs,
        &mut asset_imgs,
        &mut opaque_hrefs,
    );
    assert!(
        lit_classes >= 150,
        "expected proven classes on site/public/showcase.html, got {lit_classes}"
    );
    assert_eq!(
        opaque_classes, 0,
        "no class on site/public/showcase.html should be falsely tainted"
    );
    assert!(
        imgs >= 6,
        "expected local showcase images on site/public/showcase.html, got {imgs}"
    );
    assert_eq!(
        asset_imgs, imgs,
        "every local <img> on site/public/showcase.html must resolve assetSrc"
    );
    assert_eq!(
        first.assets.len(),
        imgs,
        "every resolved <img> on site/public/showcase.html must be recorded in extraction.assets"
    );
    assert_eq!(
        opaque_hrefs, 2,
        "only the two matchMedia-dependent demo links should keep opaque href"
    );
}

fn page(body: &str) -> m::SourceModel {
    let temp = tempfile::tempdir().expect("tempdir");
    fs::write(
        temp.path().join("index.html"),
        format!("<!doctype html><title>Home</title><body>{body}</body>"),
    )
    .expect("html");
    extract_with_assets(temp.path(), Path::new("index.html"))
        .expect("extract")
        .model
}

fn tags_under(node: &m::Node, out: &mut Vec<String>) {
    match node {
        m::Node::Element(element) => {
            out.push(element.tag.clone());
            for child in &element.children {
                tags_under(child, out);
            }
        }
        m::Node::Text(text) => out.push(serde_json::to_string(&text.parts).expect("parts")),
        _ => {}
    }
}

fn screen_content(model: &m::SourceModel, route: &str) -> String {
    let screen = model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some(route))
        .unwrap_or_else(|| panic!("no screen {route}"));
    let component = model
        .components
        .iter()
        .find(|component| component.id == screen.component)
        .expect("component");
    let mut out = Vec::new();
    tags_under(&component.root, &mut out);
    out.join(" ")
}

#[test]
fn a_dialog_inside_a_dialog_is_a_screen_of_its_own() {
    let model = page(
        r#"<button commandfor="inner">x</button><dialog id="outer"><p>Outer text</p><dialog id="inner"><i>Inner text</i></dialog></dialog>"#,
    );
    // The inner dialog stays closed on the page and while only the outer one is open.
    assert!(!screen_content(&model, "/").contains("dialog"));
    let outer = screen_content(&model, "/#overlay:outer");
    assert!(outer.contains("Outer text") && !outer.contains("Inner text"));
    let inner = screen_content(&model, "/#overlay:inner");
    assert!(inner.contains("Inner text") && !inner.contains("Outer text"));
    assert!(model.edges.iter().any(|edge| {
        edge.kind == m::EdgeKind::Present
            && edge.to
                == m::EdgeTarget::Screen {
                    screen: "route:/#overlay:inner".into(),
                }
    }));
}

#[test]
fn dialogs_whose_ids_give_the_same_name_are_told_apart() {
    let model = page(
        r#"<dialog id="정보">One</dialog><dialog id="도움">Two</dialog><dialog id="Info">Three</dialog><dialog id="info">Four</dialog>"#,
    );
    let routes: Vec<_> = model
        .screens
        .iter()
        .filter_map(|screen| screen.route.as_deref())
        .collect();
    assert_eq!(routes.len(), 5, "{routes:?}");
    assert!(screen_content(&model, "/#overlay:dialog").contains("One"));
    assert!(screen_content(&model, "/#overlay:info").contains("Three"));
}

#[test]
fn the_text_of_a_frame_is_a_document_of_its_own() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    super::page(
        root,
        "index.html",
        "<style>p{color:red}</style>",
        "<iframe srcdoc='<style>i{color:lime}</style><p>In<iframe srcdoc=\"<b>Deep</b>\"></iframe>'></iframe><iframe src='other.html'></iframe>",
    );
    let model = extract_with_assets(root, Path::new("index.html"))
        .expect("page")
        .model;
    let frame = find_tag(&model.components[0].root, "iframe").expect("frame");
    let inside = frame.embedded_document.as_deref().expect("document");
    assert!(inside.files[0].path.starts_with("index.html#srcdoc-"));
    let rules = &inside.built_css_cascade.as_ref().expect("rules");
    assert!(cascade_has_css_property(rules, "i", "color"));
    assert!(!cascade_has_css_property(rules, "p", "color"));
    let root = &inside.components[0].root;
    assert!(find_tag(root, "p").is_some());
    let deep = find_tag(root, "iframe").expect("inner frame");
    let deep = deep.embedded_document.as_deref().expect("inner document");
    assert!(find_tag(&deep.components[0].root, "b").is_some());
    m::validate(&model).expect("valid with both documents");
}

#[test]
fn local_media_limits_include_the_last_byte_and_keep_rejection_diagnostics() {
    let site = tempfile::tempdir().expect("site");
    let root = site.path();
    fs::write(
        root.join("index.html"),
        r#"<!doctype html><style>@font-face{font-family:Demo;src:url(face.woff2)}</style><img src="logo.png">"#,
    )
    .expect("page");
    for extra in [0, 1] {
        for (name, header, limit) in [
            ("logo.png", b"\x89PNG\r\n\x1a\n".as_slice(), 8 * 1024 * 1024),
            ("face.woff2", b"wOF2".as_slice(), 4 * 1024 * 1024),
        ] {
            let path = root.join(name);
            fs::write(&path, header).expect("header");
            fs::File::options()
                .write(true)
                .open(path)
                .expect("file")
                .set_len(limit + extra)
                .expect("size");
        }
        let page = extract_with_assets(root, Path::new("index.html")).expect("extract");
        assert_eq!(page.assets.len(), usize::from(extra == 0));
        for code in ["unbounded-image", "unsupported-font-resource"] {
            assert_eq!(
                page.model.diagnostics.iter().any(|d| d.code == code),
                extra == 1,
                "{code}"
            );
        }
    }
}

#[test]
fn the_structure_tags_inside_a_template_are_no_part_of_the_page() {
    let inside =
        "<template><html lang=ko><head></head><body class=in><p>x</p></body></html></template>";
    let page = |head: &str, body: &str| {
        let dir = tempfile::tempdir().expect("temp");
        let text = format!(
            "<!doctype html><html lang=en><head>{head}</head><body class=a>{body}<main>y</main></body></html>"
        );
        fs::write(dir.path().join("index.html"), text).expect("html");
        let extraction = extract_with_assets(dir.path(), Path::new("index.html")).expect("extract");
        let model = serde_json::to_value(&extraction.model).expect("model");
        let html = &model["components"][0]["root"];
        let body = &html["children"][0];
        assert_eq!(html["children"].as_array().map(Vec::len), Some(1), "{html}");
        assert_eq!(body["children"].as_array().map(Vec::len), Some(1), "{html}");
        [
            &html["props"]["lang"]["value"],
            &body["props"]["class"]["value"],
            &body["children"][0]["tag"],
        ]
        .map(|value| value.as_str().unwrap_or_default().to_owned())
    };
    assert_eq!(page(inside, ""), ["en", "a", "main"]);
    assert_eq!(page("", inside), ["en", "a", "main"]);
}
