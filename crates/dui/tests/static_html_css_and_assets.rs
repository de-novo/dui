use dui_core::source_model::{self as sm, LengthUnit, Node, StyleProperty, StyleValue};
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use dui_lang_html::extract_with_assets;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use std::fs;
use std::path::Path;

fn viewport(width: f64, height: f64) -> Viewport {
    Viewport {
        width,
        height: Some(height),
        initial_font_size: 16.0,
        color_scheme: None,
        media: MediaEnvironment::default(),
    }
}

fn style_of(element: &sm::Element, property: StyleProperty) -> Option<&StyleValue> {
    element
        .style
        .iter()
        .rev()
        .find(|decl| decl.property == property)
        .map(|decl| &decl.value)
}

fn px(value: f64) -> StyleValue {
    StyleValue::Length {
        value,
        unit: LengthUnit::Px,
    }
}

fn kw(value: &str) -> StyleValue {
    StyleValue::Keyword {
        value: value.into(),
    }
}

fn find_by_class<'a>(node: &'a Node, needle: &str) -> Option<&'a sm::Element> {
    let Node::Element(element) = node else {
        return None;
    };
    if let Some(sm::Expr::Literal { value }) = element.props.get("class")
        && value
            .as_str()
            .is_some_and(|classes| classes.split_whitespace().any(|class| class == needle))
    {
        return Some(element);
    }
    element
        .children
        .iter()
        .find_map(|child| find_by_class(child, needle))
}

fn find_by_id<'a>(node: &'a Node, needle: &str) -> Option<&'a sm::Element> {
    let Node::Element(element) = node else {
        return None;
    };
    if let Some(sm::Expr::Literal { value }) = element.props.get("id")
        && value.as_str() == Some(needle)
    {
        return Some(element);
    }
    element
        .children
        .iter()
        .find_map(|child| find_by_id(child, needle))
}

fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_box(child, id))
}

fn collect_imgs<'a>(node: &'a Node, out: &mut Vec<&'a sm::Element>) {
    let Node::Element(element) = node else {
        return;
    };
    if element.tag == "img" {
        out.push(element);
    }
    for child in &element.children {
        collect_imgs(child, out);
    }
}

#[test]
fn static_html_modern_css_resolves_and_keeps_unprovable_values_unresolved() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::write(
        root.join("style.css"),
        r#"
:root {
  --surface: #12161c;
  --accent: #3b82f6;
  --tint: color-mix(in srgb, var(--accent) 50%, transparent);
  --pad-x: clamp(16px, 2vw, 24px);
  --gap: min(16px, 1.5rem);
}
.wrap {
  max-width: 1120px;
  margin-inline: auto;
  margin-block: 12px;
  padding-inline: var(--pad-x);
  padding-block: calc(10px + 6px);
}
.badge {
  display: inline-flex;
  width: fit-content;
  gap: 8px;
  padding-inline: 12px;
  padding-block: 4px;
  background-color: var(--tint);
}
.cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
  gap: var(--gap);
}
.unprovable {
  color: light-dark(#ffffff, #000000);
  background-color: var(--undefined-token);
  grid-template-columns: repeat(auto-fill, 100px 200px);
}
"#,
    )
    .expect("style.css");
    fs::write(
        root.join("index.html"),
        concat!(
            "<!doctype html><html><head><link rel=\"stylesheet\" href=\"./style.css\"></head>",
            "<body><main class=\"wrap\">",
            "<span id=\"badge\" class=\"badge\">Browserless</span>",
            "<div id=\"cards\" class=\"cards\"><div>A</div><div>B</div><div>C</div></div>",
            "<div id=\"unprovable\" class=\"unprovable\">Honest</div>",
            "</main></body></html>"
        ),
    )
    .expect("index.html");

    let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
    sm::validate(&extraction.model).expect("valid source model");
    let expanded = expand_model(
        &extraction.model,
        &ExpandOptions {
            component: "index.html#document".into(),
            values: InputValues::default(),
            viewport: Some(viewport(1440.0, 920.0)),
            root_font_size: Some(16.0),
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand");
    let root_node = &expanded.model.components[0].root;

    let wrap = find_by_class(root_node, "wrap").expect("wrap");
    assert_eq!(style_of(wrap, StyleProperty::MaxWidth), Some(&px(1120.0)));
    assert_eq!(
        style_of(wrap, StyleProperty::MarginStart),
        Some(&kw("auto"))
    );
    assert_eq!(style_of(wrap, StyleProperty::MarginEnd), Some(&kw("auto")));
    assert_eq!(style_of(wrap, StyleProperty::MarginTop), Some(&px(12.0)));
    assert_eq!(style_of(wrap, StyleProperty::MarginBottom), Some(&px(12.0)));
    assert_eq!(style_of(wrap, StyleProperty::PaddingStart), Some(&px(24.0)));
    assert_eq!(style_of(wrap, StyleProperty::PaddingEnd), Some(&px(24.0)));
    assert_eq!(style_of(wrap, StyleProperty::PaddingTop), Some(&px(16.0)));
    assert_eq!(
        style_of(wrap, StyleProperty::PaddingBottom),
        Some(&px(16.0))
    );

    let badge = find_by_id(root_node, "badge").expect("badge");
    assert_eq!(
        style_of(badge, StyleProperty::Display),
        Some(&kw("inline-flex"))
    );
    assert_eq!(style_of(badge, StyleProperty::Width), Some(&kw("fit")));
    assert_eq!(style_of(badge, StyleProperty::ColumnGap), Some(&px(8.0)));
    assert!(
        matches!(
            style_of(badge, StyleProperty::Background),
            Some(StyleValue::Color { .. })
        ),
        "color-mix(var(--accent) 50%, transparent) must resolve to a color: {:?}",
        style_of(badge, StyleProperty::Background)
    );

    let cards = find_by_id(root_node, "cards").expect("cards");
    assert_eq!(style_of(cards, StyleProperty::Display), Some(&kw("grid")));
    assert_eq!(
        style_of(cards, StyleProperty::GridColumnMinimum),
        Some(&px(250.0))
    );
    assert_eq!(style_of(cards, StyleProperty::RowGap), Some(&px(16.0)));
    assert_eq!(style_of(cards, StyleProperty::ColumnGap), Some(&px(16.0)));

    let unprovable = find_by_id(root_node, "unprovable").expect("unprovable");
    // CSS Color 5 §light-dark: the first color unless the used color scheme is dark. No sheet
    // of the page names a scheme, so it is the light one.
    assert!(
        matches!(
            style_of(unprovable, StyleProperty::Color),
            Some(StyleValue::Color { value, .. }) if value == "#ffffff"
        ),
        "{:?}",
        style_of(unprovable, StyleProperty::Color)
    );
    assert!(
        !matches!(
            style_of(unprovable, StyleProperty::Background),
            Some(StyleValue::Color { .. })
        ),
        "undefined custom property must not fabricate a background color: {:?}",
        style_of(unprovable, StyleProperty::Background)
    );
    assert!(
        matches!(
            style_of(unprovable, StyleProperty::GridTemplateColumns),
            Some(StyleValue::Unresolved { .. })
        ) || matches!(
            style_of(unprovable, StyleProperty::GridColumnMinimum),
            Some(StyleValue::Unresolved { .. })
        ),
        "unsupported repeat(auto-fill, 100px 200px) must stay unresolved: {:?}",
        unprovable.style
    );
}

#[test]
fn static_site_expands_all_pages_and_lays_out_desktop_and_mobile_without_browser() {
    let site = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../site/public")
        .canonicalize()
        .expect("site directory");
    let extraction = extract_with_assets(&site, Path::new("showcase.html")).expect("extract site");
    sm::validate(&extraction.model).expect("valid site model");

    for component_id in [
        "showcase.html#document",
        "examples.html#document",
        "architecture.html#document",
        "cli.html#document",
    ] {
        for (width, height) in [(1440.0, 920.0), (390.0, 844.0)] {
            let expanded = expand_model(
                &extraction.model,
                &ExpandOptions {
                    component: component_id.into(),
                    values: InputValues::default(),
                    viewport: Some(viewport(width, height)),
                    root_font_size: Some(16.0),
                    settled_execution: false,
                    proven_container_inline_sizes: Default::default(),
                },
            )
            .expect("expand site screen");

            let mut unexpected_unresolved = Vec::new();
            fn audit_styles(node: &Node, out: &mut Vec<String>) {
                let Node::Element(element) = node else {
                    return;
                };
                for decl in &element.style {
                    if let StyleValue::Unresolved { reason, .. } = &decl.value
                        && decl.property != StyleProperty::TextDecorationThickness
                    {
                        out.push(format!("{}:{:?}: {reason}", element.tag, decl.property));
                    }
                }
                for child in &element.children {
                    audit_styles(child, out);
                }
            }
            audit_styles(
                &expanded.model.components[0].root,
                &mut unexpected_unresolved,
            );
            assert!(
                unexpected_unresolved.is_empty(),
                "{component_id} @ {width}x{height} had unexpected unresolved properties: {unexpected_unresolved:#?}"
            );
        }
    }

    let desktop_expanded = expand_model(
        &extraction.model,
        &ExpandOptions {
            component: "showcase.html#document".into(),
            values: InputValues::default(),
            viewport: Some(viewport(1440.0, 920.0)),
            root_font_size: Some(16.0),
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("desktop expand");
    let desktop_tree = layout_model(
        &desktop_expanded.model,
        &LayoutInput {
            component: "showcase.html#document".into(),
            width: 1440.0,
            height: 920.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        },
        &mut DeterministicTextMeasurer::default(),
    )
    .expect("desktop layout");
    let desktop_root = &desktop_expanded.model.components[0].root;
    let main = find_by_class(desktop_root, "wrap").expect("wrap");
    let main_box = find_box(&desktop_tree.root, &main.id).expect("wrap box");
    assert!((main_box.width - 1120.0).abs() < 1.0, "{main_box:?}");
    assert!((main_box.x - 160.0).abs() < 1.0, "{main_box:?}");

    let eyebrow = find_by_class(desktop_root, "eyebrow").expect("eyebrow");
    let eyebrow_box = find_box(&desktop_tree.root, &eyebrow.id).expect("eyebrow box");
    assert!(
        eyebrow_box.width > 80.0 && eyebrow_box.width < 400.0,
        "eyebrow badge should size to content rather than stretching full width: {eyebrow_box:?}"
    );

    let mut desktop_imgs = Vec::new();
    collect_imgs(desktop_root, &mut desktop_imgs);
    assert!(desktop_imgs.len() >= 6);
    for img in &desktop_imgs {
        let img_box = find_box(&desktop_tree.root, &img.id).expect("img box");
        assert!(
            img_box.width > 100.0 && img_box.height > 100.0,
            "site image must lay out with non-zero dimensions: {img_box:?}"
        );
    }

    let mobile_expanded = expand_model(
        &extraction.model,
        &ExpandOptions {
            component: "showcase.html#document".into(),
            values: InputValues::default(),
            viewport: Some(viewport(390.0, 844.0)),
            root_font_size: Some(16.0),
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("mobile expand");
    let mobile_tree = layout_model(
        &mobile_expanded.model,
        &LayoutInput {
            component: "showcase.html#document".into(),
            width: 390.0,
            height: 844.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        },
        &mut DeterministicTextMeasurer::default(),
    )
    .expect("mobile layout");
    let mobile_root = &mobile_expanded.model.components[0].root;
    let mobile_grid = find_by_class(mobile_root, "grid-3").expect("mobile grid-3");
    let mobile_grid_node = Node::Element(mobile_grid.clone());
    let mut mobile_grid_imgs = Vec::new();
    collect_imgs(&mobile_grid_node, &mut mobile_grid_imgs);
    assert_eq!(mobile_grid_imgs.len(), 3);
    let ys: Vec<f64> = mobile_grid_imgs
        .iter()
        .map(|img| {
            find_box(&mobile_tree.root, &img.id)
                .expect("mobile img box")
                .y
        })
        .collect();
    assert!(
        ys[0] < ys[1] && ys[1] < ys[2],
        "3-column grid must stack vertically at 390px: {ys:?}"
    );
}

/// `fixtures/html-viewport`: a root that keeps room for its scrollbar, and text fields on lines
/// of 20 and 48 px. The widths follow CSS Overflow 3 §3.3 with the 10 px that Chrome 159 on
/// Linux gives a thin classic scrollbar (#2252), and the places on the lines CSS 2.1 §10.8.1:
/// the text of a field stands on the baseline of its line (#2253). All line heights are given,
/// so no place depends on a font. The font of the deterministic measurer has a height with a
/// fraction, which moves the field on the taller line by half a pixel.
#[test]
fn html_viewport_example_keeps_the_gutter_free_and_the_fields_on_their_lines() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/html-viewport")
        .canonicalize()
        .expect("fixture");
    let extraction = extract_with_assets(&project, Path::new("index.html")).expect("extract");
    sm::validate(&extraction.model).expect("valid source model");
    let classic = sm::ScrollbarEnvironment {
        kind: sm::ScrollbarType::Classic,
        auto_thickness: Some(15.0),
        thin_thickness: Some(10.0),
    };
    let overlay = sm::ScrollbarEnvironment {
        kind: sm::ScrollbarType::Overlay,
        auto_thickness: None,
        thin_thickness: None,
    };
    for (width, height) in [(1440.0, 920.0), (390.0, 844.0)] {
        for (scrollbar, gutter) in [(classic, 10.0), (overlay, 0.0)] {
            let mut values = InputValues::default();
            values.environment.scrollbar = Some(scrollbar);
            let component = "index.html#document";
            let expanded = expand_model(
                &extraction.model,
                &ExpandOptions {
                    component: component.into(),
                    values,
                    viewport: Some(viewport(width, height)),
                    root_font_size: Some(16.0),
                    settled_execution: false,
                    proven_container_inline_sizes: Default::default(),
                },
            )
            .expect("expand");
            let tree = layout_model(
                &expanded.model,
                &LayoutInput {
                    component: component.into(),
                    width,
                    height,
                    root_font_size: Some(16.0),
                    font_scale: None,
                    zoom: None,
                    color_scheme: None,
                },
                &mut DeterministicTextMeasurer::default(),
            )
            .expect("layout");
            let root = &expanded.model.components[0].root;
            let page = width - gutter;
            let column = f64::min(page, 384.0);
            let field = (page - column) / 2.0 + 24.0;
            for (id, x, y, w, h) in [
                ("column", field - 24.0, 0.0, column, 80.0),
                ("line", field, 0.0, column - 48.0, 32.0),
                ("email", field, 0.0, column - 48.0, 32.0),
                ("tall", field, 32.0, column - 48.0, 48.0),
                ("name", field, 40.0, column - 48.0, 32.0),
                ("half", 0.0, 80.0, page / 2.0, 8.0),
                ("half-vw", 0.0, 88.0, page / 2.0, 8.0),
            ] {
                let element = find_by_id(root, id).expect(id);
                let node = find_box(&tree.root, &element.id).expect(id);
                for (got, want) in [(node.x, x), (node.y, y), (node.width, w), (node.height, h)] {
                    assert!(
                        (got - want).abs() <= 0.5,
                        "{id} at {width} with a gutter of {gutter}: {node:?}"
                    );
                }
            }
        }
    }
}
