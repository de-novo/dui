//! Direction and writing mode of static HTML pages: the `dir` attribute, `bdi`, inline and
//! stylesheet `direction`, and logical properties resolved by the element's own proven
//! writing mode. Expected values were measured in Chrome 159 (headless shell,
//! `getComputedStyle` and `getBoundingClientRect`, 800x600 viewport).

use dui_core::source_model::{self as sm, LengthUnit, Node, StyleProperty as P, StyleValue};
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use dui_lang_html::extract_with_assets;
use dui_layout::{
    BoxNode, DeterministicTextMeasurer, LayoutInput, TextMeasure, TextMeasurer, TextStyle,
    layout_model,
};
use std::fs;

#[path = "writing_direction/vertical_boxes.rs"]
mod vertical_boxes;

struct Page {
    model: sm::SourceModel,
    boxes: BoxNode,
}

fn page(body: &str, css: &str) -> Page {
    document(
        &format!(
            "<!doctype html><html><head><style>body{{margin:0;font:16px/20px Arial}}{css}</style></head><body>{body}</body></html>"
        ),
        None,
    )
}

/// The path of elements from `node` down to the element whose id is `id`.
fn path_to<'a>(node: &'a Node, id: &str, out: &mut Vec<&'a sm::Element>) -> bool {
    let Node::Element(element) = node else {
        return false;
    };
    out.push(element);
    if let Some(sm::Expr::Literal { value }) = element.props.get("id")
        && value.as_str() == Some(id)
    {
        return true;
    }
    if element.children.iter().any(|child| path_to(child, id, out)) {
        return true;
    }
    out.pop();
    false
}

/// Lay out `html`; with `mount`, only the element with that id is the component, and its
/// ancestors become the document facts a mounted component sees (`mountAncestors`).
fn document(html: &str, mount: Option<&str>) -> Page {
    document_measured(html, mount, &mut DeterministicTextMeasurer::default())
}

fn document_measured(html: &str, mount: Option<&str>, measurer: &mut dyn TextMeasurer) -> Page {
    let dir = tempfile::tempdir().expect("dir");
    fs::write(dir.path().join("index.html"), html).expect("index.html");
    let extraction =
        extract_with_assets(dir.path(), std::path::Path::new("index.html")).expect("extract");
    let mut model = extraction.model;
    if let Some(id) = mount {
        let mut path = Vec::new();
        assert!(path_to(&model.components[0].root, id, &mut path), "{id}");
        let target = path.pop().expect("target").clone();
        let facts = path
            .iter()
            .map(|element| sm::DocumentElementFacts {
                tag: element.tag.clone(),
                closed: true,
                classes: Vec::new(),
                attributes: {
                    let mut attributes: std::collections::BTreeMap<String, String> = element
                        .props
                        .iter()
                        .filter_map(|(name, value)| match value {
                            sm::Expr::Literal { value } => {
                                value.as_str().map(|text| (name.clone(), text.to_owned()))
                            }
                            _ => None,
                        })
                        .collect();
                    // The extractor keeps a style attribute as inline declarations.
                    let inline: Vec<String> = element
                        .style
                        .iter()
                        .filter(|declaration| declaration.from.syntax == sm::StyleSyntax::Inline)
                        .map(|declaration| declaration.from.text.clone())
                        .chain(
                            element
                                .unmodeled_style
                                .iter()
                                .filter(|style| style.syntax == sm::StyleSyntax::Inline)
                                .map(|style| style.text.clone()),
                        )
                        .collect();
                    if !inline.is_empty() {
                        attributes.insert("style".into(), inline.join(" "));
                    }
                    attributes
                },
                location: element.location.clone(),
            })
            .collect();
        model.components[0].root = Node::Element(target);
        let mut style = model.document_style.clone().unwrap_or_default();
        style.mount_ancestors = facts;
        model.document_style = Some(style);
    }
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: "index.html#document".into(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width: 800.0,
                height: Some(600.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: MediaEnvironment::default(),
            }),
            root_font_size: Some(16.0),
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand");
    let tree = layout_model(
        &expanded.model,
        &LayoutInput {
            component: "index.html#document".into(),
            width: 800.0,
            height: 600.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        },
        measurer,
    )
    .expect("layout");
    Page {
        model: expanded.model,
        boxes: tree.root,
    }
}

fn find<'a>(node: &'a Node, id: &str) -> Option<&'a sm::Element> {
    let Node::Element(element) = node else {
        return None;
    };
    if let Some(sm::Expr::Literal { value }) = element.props.get("id")
        && value.as_str() == Some(id)
    {
        return Some(element);
    }
    element.children.iter().find_map(|child| find(child, id))
}

fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_box(child, id))
}

impl Page {
    fn element(&self, id: &str) -> &sm::Element {
        find(&self.model.components[0].root, id).unwrap_or_else(|| panic!("element {id}"))
    }

    fn style(&self, id: &str, property: P) -> Option<&StyleValue> {
        self.element(id)
            .style
            .iter()
            .rev()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value)
    }

    fn rect(&self, id: &str) -> (f64, f64, f64, f64) {
        let model_id = self.element(id).id.clone();
        let node = find_box(&self.boxes, &model_id).unwrap_or_else(|| panic!("box {id}"));
        (node.x, node.y, node.width, node.height)
    }

    fn layout_unresolved(&self, id: &str) -> Vec<String> {
        let model_id = self.element(id).id.clone();
        find_box(&self.boxes, &model_id)
            .map(|node| node.unresolved.clone())
            .unwrap_or_default()
    }
}

fn px(value: f64) -> Option<StyleValue> {
    Some(StyleValue::Length {
        value,
        unit: LengthUnit::Px,
    })
}

fn kw(value: &str) -> Option<StyleValue> {
    Some(StyleValue::Keyword {
        value: value.into(),
    })
}

#[test]
fn dir_rtl_maps_physical_and_logical_sides_in_one_cascade_order() {
    let page = page(
        concat!(
            r#"<div id="a" dir="rtl"><div id="b" class="b"></div><div id="c" class="c"></div></div>"#,
            r#"<div id="d" style="direction:rtl" dir="ltr"><div id="e" class="b"></div></div>"#,
        ),
        ".b{margin-inline-start:10px;margin-left:3px;padding-inline-end:7px;width:100px;height:10px}\
         .c{margin-left:5px;margin-inline-start:11px;width:100px;height:10px}",
    );
    assert_eq!(page.style("a", P::WritingDirection), kw("rtl").as_ref());
    // Chrome: margin-right 10px (the inline start), margin-left 3px, padding-left 7px.
    assert_eq!(page.style("b", P::MarginStart), px(10.0).as_ref());
    assert_eq!(page.style("b", P::MarginEnd), px(3.0).as_ref());
    assert_eq!(page.style("b", P::PaddingEnd), px(7.0).as_ref());
    assert_eq!(page.rect("b"), (683.0, 0.0, 107.0, 10.0));
    // Chrome: margin-left 5px, margin-right 11px.
    assert_eq!(page.style("c", P::MarginStart), px(11.0).as_ref());
    assert_eq!(page.style("c", P::MarginEnd), px(5.0).as_ref());
    assert_eq!(page.rect("c"), (689.0, 10.0, 100.0, 10.0));
    // An author `direction` outranks the user-agent rule of the `dir` attribute.
    assert_eq!(page.style("d", P::WritingDirection), kw("rtl").as_ref());
    assert_eq!(page.rect("e"), (683.0, 20.0, 107.0, 10.0));
}

#[test]
fn dir_auto_and_bdi_take_the_first_strong_character() {
    let page = page(
        concat!(
            r#"<div id="f" dir="auto">שלום abc<div id="g" class="b"></div></div>"#,
            r#"<div id="h" dir="auto"><span dir="rtl">שלום</span> abc<div id="i" class="b"></div></div>"#,
            r#"<div id="j" dir="rtl"><div id="k" dir="auto">123</div><bdi id="n">שלום</bdi></div>"#,
            r#"<div id="l" style="direction:rtl"><div id="m" dir="foo" class="b"></div></div>"#,
        ),
        ".b{margin-inline-start:10px;margin-left:3px;padding-inline-end:7px;width:100px;height:10px}",
    );
    assert_eq!(page.style("f", P::WritingDirection), kw("rtl").as_ref());
    assert_eq!(page.rect("g"), (683.0, 20.0, 107.0, 10.0));
    // The `dir=rtl` span is skipped, so `abc` decides ltr.
    assert_eq!(page.style("h", P::WritingDirection), kw("ltr").as_ref());
    assert_eq!(page.style("i", P::MarginStart), px(3.0).as_ref());
    assert_eq!(page.rect("i"), (3.0, 50.0, 107.0, 10.0));
    assert_eq!(page.rect("m"), (683.0, 100.0, 107.0, 10.0));
    // No strong character: ltr, even inside an rtl parent.
    assert_eq!(page.style("k", P::WritingDirection), kw("ltr").as_ref());
    assert_eq!(page.style("n", P::WritingDirection), kw("rtl").as_ref());
    // An invalid `dir` value applies no rule: the element inherits rtl.
    assert_eq!(page.style("m", P::WritingDirection), None);
    assert_eq!(page.style("m", P::MarginStart), px(10.0).as_ref());
    assert_eq!(page.style("m", P::MarginEnd), px(3.0).as_ref());
}

#[test]
fn inline_declarations_and_physical_families_follow_rtl() {
    let page = page(
        concat!(
            r#"<div dir="rtl"><div id="b1" class="box" style="margin-left:4px;margin-inline-start:12px"></div></div>"#,
            r#"<div dir="rtl"><div id="b2" class="box" style="margin:1px 2px 3px 9px"></div></div>"#,
            r#"<div dir="rtl"><div id="b4" class="box bl"></div></div>"#,
            r#"<div dir="rtl" class="rel"><div id="b5" class="ins"></div></div>"#,
            r#"<div dir="rtl"><div id="b6" class="box rad"></div></div>"#,
            r#"<div dir="rtl"><div id="b8" style="direction:ltr !important"><div id="c8" class="box" style="margin-inline-start:6px"></div></div></div>"#,
        ),
        ".box{height:10px;width:100px}\
         .bl{border-left:2px solid red;border-inline-start-width:5px}\
         .ins{position:absolute;inset-inline-start:7px;top:0;width:10px;height:10px}\
         .rad{border-top-left-radius:3px;border-start-start-radius:9px}\
         .rel{position:relative;height:20px}",
    );
    // Chrome: margin-left 4px, margin-right 12px; x 688.
    assert_eq!(page.style("b1", P::MarginStart), px(12.0).as_ref());
    assert_eq!(page.style("b1", P::MarginEnd), px(4.0).as_ref());
    assert_eq!(page.rect("b1").0, 688.0);
    // Chrome: margin-left 9px, margin-right 2px; x 698.
    assert_eq!(page.style("b2", P::MarginStart), px(2.0).as_ref());
    assert_eq!(page.style("b2", P::MarginEnd), px(9.0).as_ref());
    assert_eq!(page.rect("b2"), (698.0, 11.0, 100.0, 10.0));
    // Chrome: border-left-width 2px; the logical start width is the right border.
    assert_eq!(page.style("b4", P::BorderLeftWidth), px(2.0).as_ref());
    assert_eq!(page.rect("b4"), (698.0, 24.0, 102.0, 10.0));
    // Chrome: right 7px, x 783.
    assert_eq!(page.style("b5", P::Right), px(7.0).as_ref());
    assert_eq!(page.rect("b5"), (783.0, 34.0, 10.0, 10.0));
    // Chrome: border-top-left-radius 3px, border-top-right-radius 9px.
    assert_eq!(page.style("b6", P::BorderTopLeftRadius), px(3.0).as_ref());
    assert_eq!(page.style("b6", P::BorderTopRightRadius), px(9.0).as_ref());
    // An important inline `direction: ltr` wins; Chrome: margin-left 6px, x 6.
    assert_eq!(page.style("b8", P::WritingDirection), kw("ltr").as_ref());
    assert_eq!(page.style("c8", P::MarginStart), px(6.0).as_ref());
    assert_eq!(page.rect("c8").0, 6.0);
}

#[test]
fn vertical_writing_modes_map_axes_and_sides() {
    let page = page(
        r#"<div id="v" class="v"></div><div id="w" class="w"></div>"#,
        ".v{writing-mode:vertical-lr;inline-size:50px;block-size:20px;border-block-start:3px solid red}\
         .w{writing-mode:tb-rl;width:30px;height:40px;margin-top:4px}",
    );
    // Chrome: width 20px, height 50px, border-left-width 3px.
    assert_eq!(page.style("v", P::WritingMode), kw("vertical-lr").as_ref());
    assert_eq!(page.style("v", P::Width), px(20.0).as_ref());
    assert_eq!(page.style("v", P::Height), px(50.0).as_ref());
    assert_eq!(page.style("v", P::BorderLeftWidth), px(3.0).as_ref());
    // The outer boxes in the horizontal parent: Chrome 0,0 23x50 and 0,54 30x40.
    assert_eq!(page.rect("v"), (0.0, 0.0, 23.0, 50.0));
    assert_eq!(page.rect("w").2, 30.0);
    assert_eq!(page.rect("w").3, 40.0);
    // The SVG keyword `tb-rl` computes to vertical-rl.
    assert_eq!(page.style("w", P::WritingMode), kw("vertical-rl").as_ref());
    // A physical margin keeps its side in a vertical mode: Chrome margin-top 4px, y 54.
    assert_eq!(page.style("w", P::MarginTop), px(4.0).as_ref());
    assert_eq!(page.rect("w").1, 54.0);
    for id in ["v", "w"] {
        assert!(
            page.layout_unresolved(id).is_empty(),
            "{id}: {:?}",
            page.layout_unresolved(id)
        );
    }
}

#[test]
fn rtl_flex_grid_margins_floats_scroll_and_tables_match_chrome() {
    let page = page(
        concat!(
            r#"<div class="flex" dir="rtl"><div id="f1"></div><div id="f2"></div><div id="f3"></div></div>"#,
            r#"<div class="flex" dir="rtl" style="justify-content:flex-end"><div id="f5"></div><div id="f6"></div></div>"#,
            r#"<div class="grid" dir="rtl"><div id="g1"></div><div id="g2"></div><div id="g3"></div></div>"#,
            r#"<div dir="rtl" style="width:500px"><div id="o1" class="over" style="height:5px"></div><div id="o2" class="over2" style="height:5px"></div></div>"#,
            r#"<div class="abs" dir="rtl"><span>x</span><div id="ab1" class="a"></div><div id="ab2" class="a" style="left:5px"></div></div>"#,
            r#"<div class="fl" dir="rtl"><div id="fl1" class="f"></div><div id="fl2" class="f"></div><div id="fl3" class="g"></div></div>"#,
            r#"<div id="t1" class="ta" dir="rtl"><span>abc</span></div>"#,
            r#"<div id="sc" class="scroll" dir="rtl"><div id="sc1"></div></div>"#,
            r#"<div dir="rtl" style="width:300px"><table id="tab" style="border-spacing:0"><tr><td id="td1" style="width:40px;padding:0">a</td><td id="td2" style="width:50px;padding:0">b</td></tr></table></div>"#,
        ),
        ".flex{display:flex;width:300px;gap:10px}.flex>div{width:50px;height:10px}\
         .grid{display:grid;grid-template-columns:50px 60px 70px;width:300px}.grid>div{height:10px}\
         .over{width:200px;margin-left:auto;margin-right:auto}\
         .over2{width:200px;margin-left:30px;margin-right:30px}\
         .abs{position:relative;width:300px;height:30px}.abs>.a{position:absolute;width:20px;height:20px}\
         .fl{width:300px}.fl>.f{float:left;width:40px;height:10px}\
         .fl>.g{float:inline-start;width:30px;height:10px}\
         .ta{width:300px}\
         .scroll{width:200px;height:50px;overflow:scroll}.scroll>div{width:400px;height:10px}",
    );
    // Chrome 159 rectangles (x, y, width, height).
    assert_eq!(page.rect("f1"), (250.0, 0.0, 50.0, 10.0));
    assert_eq!(page.rect("f2"), (190.0, 0.0, 50.0, 10.0));
    assert_eq!(page.rect("f3"), (130.0, 0.0, 50.0, 10.0));
    assert_eq!(page.rect("f5"), (60.0, 10.0, 50.0, 10.0));
    assert_eq!(page.rect("f6"), (0.0, 10.0, 50.0, 10.0));
    assert_eq!(page.rect("g1"), (250.0, 20.0, 50.0, 10.0));
    assert_eq!(page.rect("g2"), (190.0, 20.0, 60.0, 10.0));
    assert_eq!(page.rect("g3"), (120.0, 20.0, 70.0, 10.0));
    // Auto margins centre; over-constrained rtl ignores margin-left (CSS 2.1 §10.3.3).
    assert_eq!(page.rect("o1"), (150.0, 30.0, 200.0, 5.0));
    assert_eq!(page.rect("o2"), (270.0, 35.0, 200.0, 5.0));
    // Block-level static position: the inline start edge, below the preceding line.
    assert_eq!(page.rect("ab1"), (280.0, 60.0, 20.0, 20.0));
    assert_eq!(page.rect("ab2"), (5.0, 60.0, 20.0, 20.0));
    assert!(
        page.layout_unresolved("ab1").is_empty(),
        "{:?}",
        page.layout_unresolved("ab1")
    );
    assert_eq!(page.rect("fl1"), (0.0, 70.0, 40.0, 10.0));
    assert_eq!(page.rect("fl2"), (40.0, 70.0, 40.0, 10.0));
    assert_eq!(page.rect("fl3"), (270.0, 70.0, 30.0, 10.0));
    assert_eq!(page.rect("t1"), (0.0, 70.0, 300.0, 20.0));
    // rtl scroll content overflows to the left.
    assert_eq!(page.rect("sc1"), (-200.0, 90.0, 400.0, 10.0));
    assert_eq!(page.rect("tab").0, 210.0);
    assert_eq!(page.rect("td1").0, 260.0);
    assert_eq!(page.rect("td2").0, 210.0);
}

#[test]
fn block_level_static_position_follows_the_preceding_line_or_is_reported() {
    let page = page(
        concat!(
            r#"<div class="abs"><span>x</span><div id="l1" class="a"></div><div id="l2" class="a" style="top:2px"></div><div id="l3">blk</div></div>"#,
            r#"<div class="abs" dir="rtl"><span>x</span><div id="m1" class="a"></div><span>y</span></div>"#,
            r#"<div class="abs" dir="rtl"><span>x</span><span id="n1" class="a"></span></div>"#,
            r#"<div class="abs" dir="rtl"><span>x</span><div id="q1" class="a" style="margin-right:5px;margin-left:9px"></div></div>"#,
            r#"<div class="abs"><span>x</span><div id="s1" class="a"></div><span>y</span></div>"#,
        ),
        ".abs{position:relative;width:300px;height:30px}.a{position:absolute;width:20px;height:20px}",
    );
    // Chrome 159 rectangles.
    assert_eq!(page.rect("l1"), (0.0, 20.0, 20.0, 20.0));
    assert_eq!(page.rect("l2"), (0.0, 2.0, 20.0, 20.0));
    assert_eq!(page.rect("l3"), (0.0, 20.0, 300.0, 20.0));
    // Inline text after the box in the same line: the box still starts below the line.
    assert_eq!(page.rect("m1"), (280.0, 50.0, 20.0, 20.0));
    assert_eq!(page.rect("s1"), (0.0, 140.0, 20.0, 20.0));
    // rtl: the right margin edge on the right content edge.
    assert_eq!(page.rect("q1"), (275.0, 110.0, 20.0, 20.0));
    for id in ["m1", "q1", "s1"] {
        assert!(
            page.layout_unresolved(id).is_empty(),
            "{id}: {:?}",
            page.layout_unresolved(id)
        );
    }
    // Chrome puts n1 at 272,60 after the bidi run "x" before it; the advance of
    // "x" differs from Chrome's by less than one pixel.
    let (x, y, _, _) = page.rect("n1");
    assert!((x - 272.0).abs() < 1.0 && y == 60.0, "n1 at {x},{y}");
    assert!(
        page.layout_unresolved("n1").is_empty(),
        "{:?}",
        page.layout_unresolved("n1")
    );
}

fn unresolved(value: Option<&StyleValue>) -> bool {
    matches!(value, Some(StyleValue::Unresolved { .. }))
}

#[test]
fn prefixed_axis_longhands_and_logical_intrinsic_sizes_follow_chrome() {
    let page = page(
        concat!(
            r#"<div id="a" class="a">a</div><div id="b" class="b">b</div>"#,
            r#"<table id="c" class="c"></table><table id="d" class="d"></table>"#,
            r#"<table id="e" style="border-spacing:1px 2px;-webkit-border-vertical-spacing:9px"></table>"#,
            r#"<div id="ci" style="contain:size;contain-intrinsic-inline-size:50px;contain-intrinsic-block-size:30px;width:max-content"></div>"#,
            r#"<div dir="rtl"><div id="g" class="g"></div></div>"#,
        ),
        ".a{-webkit-transform-origin-x:10px;transform-origin:1px 2px}\
         .b{transform-origin:1px 2px;-webkit-transform-origin-x:10px}\
         .c{-webkit-border-horizontal-spacing:7px;border-spacing:1px 2px}\
         .d{border-spacing:1px 2px;-webkit-border-horizontal-spacing:7px}\
         .g{contain-intrinsic-width:5px;contain-intrinsic-inline-size:9px}",
    );
    // Chrome: a `1px 2px`; c `1px 2px`. A later shorthand wins every axis.
    assert_eq!(page.style("a", P::TransformOriginX), px(1.0).as_ref());
    assert_eq!(page.style("a", P::TransformOriginY), px(2.0).as_ref());
    assert!(matches!(
        page.style("c", P::BorderSpacing),
        Some(StyleValue::BorderSpacing { .. })
    ));
    // Chrome: b `10px 2px`, d `7px 2px`, e `1px 9px`: one axis from each declaration,
    // which the one model declaration cannot hold.
    assert!(unresolved(page.style("b", P::TransformOriginX)));
    assert!(unresolved(page.style("b", P::TransformOriginY)));
    assert!(unresolved(page.style("d", P::BorderSpacing)));
    assert!(unresolved(page.style("e", P::BorderSpacing)));
    // Chrome: 50x30, and the logical spelling wins by order in rtl (9px).
    assert_eq!(page.rect("ci").2, 50.0);
    assert_eq!(page.rect("ci").3, 30.0);
    assert_eq!(
        page.style("g", P::ContainedIntrinsicWidth),
        px(9.0).as_ref()
    );
}

#[test]
fn a_component_mounted_in_an_rtl_document_is_laid_out_right_to_left() {
    // Chrome 159: a = (700, 0, 100, 20) in each document; an own dir=ltr wins (x = 10).
    let component = r#"<main id="m"><div id="a" style="width:100px;height:20px;margin-left:10px">abc</div></main>"#;
    for html in [
        format!(
            "<!doctype html><html dir=\"rtl\"><head><style>body{{margin:0}}</style></head><body>{component}</body></html>"
        ),
        format!(
            "<!doctype html><html><head><style>body{{margin:0;direction:rtl}}</style></head><body>{component}</body></html>"
        ),
        format!(
            "<!doctype html><html style=\"direction:rtl\"><head><style>body{{margin:0}}</style></head><body>{component}</body></html>"
        ),
    ] {
        let page = document(&html, Some("m"));
        assert_eq!(page.style("a", P::MarginEnd), px(10.0).as_ref(), "{html}");
        assert_eq!(page.rect("a"), (700.0, 0.0, 100.0, 20.0), "{html}");
    }
    let own = document(
        r#"<!doctype html><html dir="rtl"><head><style>body{margin:0}</style></head><body><main id="m" dir="ltr"><div id="a" style="width:100px;height:20px;margin-left:10px">abc</div></main></body></html>"#,
        Some("m"),
    );
    assert_eq!(own.rect("a"), (10.0, 0.0, 100.0, 20.0));
}

#[test]
fn html_and_body_inline_direction_and_dir_auto_reach_the_page() {
    // Chrome 159: x = 700 for an inline rtl on body or html; `dir=auto` over ltr text is ltr.
    for html in [
        r#"<!doctype html><html><head><style>body{margin:0}</style></head><body style="direction:rtl"><div id="a" style="margin-left:40px;width:100px;height:10px"></div></body></html>"#,
        r#"<!doctype html><html style="direction:rtl"><head><style>body{margin:0}.m{margin-left:40px}</style></head><body><div id="a" class="m" style="width:100px;height:10px"></div></body></html>"#,
    ] {
        let page = document(html, None);
        assert_eq!(page.rect("a"), (700.0, 0.0, 100.0, 10.0), "{html}");
    }
    let auto = document(
        r#"<!doctype html><html><head><style>body{margin:0}</style></head><body dir="auto">abc<div id="a" style="margin-left:40px;width:100px;height:10px"></div></body></html>"#,
        None,
    );
    assert_eq!(auto.style("a", P::MarginStart), px(40.0).as_ref());
    assert_eq!(auto.rect("a").0, 40.0);
}

#[test]
fn inline_sides_compete_with_stylesheet_and_user_agent_values_on_their_real_side() {
    // Chrome 159 in rtl: ul padding-right 40px; inline margin-left:0 beats .k; `.s` keeps
    // its margin-right 5px and the inline margin-left 4px wins (x = 695).
    let page = page(
        concat!(
            r#"<div dir="rtl"><ul id="u" style="padding-left:0;margin:0"><li>x</li></ul></div>"#,
            r#"<div dir="rtl"><div id="k" class="k" style="margin-left:0;width:100px;height:10px"></div></div>"#,
            r#"<div dir="rtl"><div id="s" class="s" style="margin-left:4px;width:100px;height:10px"></div></div>"#,
            r#"<div dir="rtl"><p id="p" style="margin-left:7px;margin-top:0;margin-bottom:0;width:100px">x</p></div>"#,
        ),
        ".k{margin-left:20px}.s{margin-left:9px;margin-right:5px}",
    );
    assert_eq!(page.style("u", P::PaddingStart), px(40.0).as_ref());
    assert_eq!(page.style("u", P::PaddingEnd), px(0.0).as_ref());
    assert_eq!(page.style("k", P::MarginEnd), px(0.0).as_ref());
    assert_eq!(page.rect("k").0, 700.0);
    // Chrome y = 30 below a 20px list; the list item's marker strut makes dui's list
    // 20.36px high in either direction, so y is taken from the list.
    assert_eq!(
        page.rect("s"),
        (695.0, page.rect("u").3 + 10.0, 100.0, 10.0)
    );
    assert_eq!(page.rect("p").0, 700.0);
    assert_eq!(page.style("p", P::MarginEnd), px(7.0).as_ref());
}

/// A TSX component through extraction, expansion and layout.
fn tsx(source: &str) -> Page {
    let dir = tempfile::tempdir().expect("dir");
    fs::write(dir.path().join("App.tsx"), source).expect("App.tsx");
    let model =
        dui_lang_typescript::extract(dir.path(), std::path::Path::new("App.tsx")).expect("extract");
    let component = model.components[0].id.clone();
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: component.clone(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: Some(16.0),
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand");
    let tree = layout_model(
        &expanded.model,
        &LayoutInput {
            component,
            width: 800.0,
            height: 600.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        },
        &mut DeterministicTextMeasurer::default(),
    )
    .expect("layout");
    Page {
        model: expanded.model,
        boxes: tree.root,
    }
}

#[test]
fn numeric_style_object_sides_become_px_on_the_one_side_they_name() {
    // Chrome, with the values React writes (`40` → `40px`, `lineHeight: 2` stays a number):
    // a (40,0,100,10), b (5,10,100,10), c (0,20,104,10), d (0,30,100,32), e (40,62,100,10).
    let page = tsx(r#"export default function App() {
  return <main id="root">
    <div id="a" style={{ marginLeft: 40, width: 100, height: 10 }} />
    <div id="b" style={{ position: "relative", left: 5, width: 100, height: 10 }} />
    <div id="c" style={{ paddingLeft: "4px", width: 100, height: 10 }} />
    <div id="d" style={{ width: 100, marginLeft: 0, lineHeight: 2 }}>x</div>
    <div id="e" style={{ width: 100, height: 10, marginLeft: "40px" }} />
  </main>;
}
"#);
    assert_eq!(page.style("a", P::MarginStart), px(40.0).as_ref());
    assert_eq!(page.style("a", P::MarginEnd), None);
    assert_eq!(page.style("e", P::MarginEnd), None);
    assert_eq!(page.style("c", P::PaddingEnd), None);
    assert_eq!(page.rect("a"), (40.0, 0.0, 100.0, 10.0));
    assert_eq!(page.rect("b"), (5.0, 10.0, 100.0, 10.0));
    assert_eq!(page.rect("c"), (0.0, 20.0, 104.0, 10.0));
    assert_eq!(page.rect("d"), (0.0, 30.0, 100.0, 32.0));
    assert_eq!(page.rect("e"), (40.0, 62.0, 100.0, 10.0));
    for id in ["a", "b", "c", "d", "e"] {
        assert!(page.element(id).unresolved_style.is_empty(), "{id}");
    }
}

#[test]
fn dir_and_input_types_match_untrimmed_and_only_text_inputs_read_their_value() {
    // Chrome: dir=" rtl " is invalid (c at x=7, ltr); a dir=auto checkbox with a Hebrew value
    // is ltr, a text input rtl; type=" tel " is not tel, so it inherits rtl.
    let page = page(
        r#"<div id=s dir=" rtl "><div id=c style="margin-left:7px;width:100px;height:10px"></div></div>
<input id=k type=checkbox dir=auto value="שלום" style="margin-left:20px">
<input id=t type=text dir=auto value="שלום" style="margin-left:20px">
<div dir=rtl><input id=r type=" tel " style="margin-left:20px"></div>"#,
        "",
    );
    assert_eq!(page.rect("c").0, 7.0);
    assert_eq!(page.style("c", P::MarginStart), px(7.0).as_ref());
    assert_eq!(page.style("k", P::MarginStart), px(20.0).as_ref());
    assert_eq!(page.style("t", P::MarginEnd), px(20.0).as_ref());
    assert_eq!(page.style("r", P::MarginEnd), px(20.0).as_ref());
}

#[test]
fn a_lone_prefixed_axis_in_the_stylesheet_is_reported() {
    // Chrome: transform-origin `10px 5px`, which the one model declaration cannot hold.
    let page = page(
        r#"<div id="p" class="p"></div>"#,
        ".p{-webkit-transform-origin-x:10px;transform:rotate(9deg);width:100px;height:10px}",
    );
    assert!(unresolved(page.style("p", P::TransformOriginX)));
}

#[test]
fn an_animated_logical_axis_leaves_the_other_physical_axis_alone() {
    // Chrome: the animated block-size does not touch width, which stays 100px in ltr.
    let page = page(
        r#"<div id="b" class="a b"></div>"#,
        ".b{width:100px;height:10px} .a{animation:x 1s} @keyframes x{from{block-size:0}to{block-size:50px}}",
    );
    assert_eq!(page.style("b", P::Width), px(100.0).as_ref());
    assert_eq!(page.rect("b").2, 100.0);
}

impl Page {
    /// The text pieces of a block's lines as (text, x), left to right.
    fn pieces(&self, id: &str) -> Vec<(String, f64)> {
        let model_id = self.element(id).id.clone();
        let node = find_box(&self.boxes, &model_id).unwrap_or_else(|| panic!("box {id}"));
        let mut pieces: Vec<(String, f64)> = node
            .text_lines
            .iter()
            .filter(|fragment| !fragment.text.trim().is_empty())
            .map(|fragment| (fragment.text.clone(), fragment.x - node.x))
            .collect();
        pieces.sort_by(|left, right| left.1.total_cmp(&right.1));
        pieces
    }
}

/// The pieces with x in character cells of a monospace face.
fn cells(found: Vec<(String, f64)>, advance: f64) -> Vec<(String, f64)> {
    found
        .into_iter()
        .map(|(text, x)| (text, (x / advance * 100.0).round() / 100.0))
        .collect()
}

fn pieces(list: &[(&str, f64)]) -> Vec<(String, f64)> {
    list.iter()
        .map(|(text, x)| ((*text).to_owned(), *x))
        .collect()
}

#[test]
fn dir_bdi_and_bdo_isolate_their_text_as_the_user_agent_rules_say() {
    // Chrome 20px Courier New (12px cells): a x@0 !@12 a@24 b@36 y@48 (the rtl span is
    // isolated); b x@0 !@12 ב@24 א@36 y@48; c in logical order. Compared in cells, since the
    // deterministic measurer's advance is not Courier New's.
    let page = page(
        "<div id=a>x<span dir=rtl>ab!</span>y</div><div id=b>x<bdi>אב!</bdi>y</div>\
         <div id=c>x<span>ab!</span>y</div><bdo id=o dir=rtl>abc</bdo>\
         <pre id=p dir=auto>a</pre><span id=n dir=foo>a</span>",
        "div{font:20px/20px 'Courier New'}",
    );
    // One cell: the x of the "y" of c, four cells in.
    let advance = page.pieces("c").last().map_or(0.0, |(_, x)| *x) / 4.0;
    let cell = |id| cells(page.pieces(id), advance);
    assert_eq!(
        cell("a"),
        pieces(&[("x", 0.0), ("!", 1.0), ("ab", 2.0), ("y", 4.0)])
    );
    // The isolate's level takes the "!", so the bdi is one right-to-left run drawn from
    // its right end: "!" left of the Hebrew, as in Chrome. The measurer's Hebrew advance is
    // not a Courier New cell, so only the order is compared after it.
    let b: Vec<String> = page.pieces("b").into_iter().map(|(text, _)| text).collect();
    assert_eq!(b, ["x", "אב!", "y"]);
    assert_eq!(cell("b")[1].1, 1.0);
    assert_eq!(cell("c"), pieces(&[("x", 0.0), ("ab!", 1.0), ("y", 4.0)]));
    // Chrome: isolate-override, plaintext, and normal for an invalid dir.
    assert_eq!(
        page.style("o", P::BidiMode),
        kw("isolate-override").as_ref()
    );
    assert_eq!(page.style("p", P::BidiMode), kw("plaintext").as_ref());
    assert_eq!(page.style("n", P::BidiMode), None);
}

impl Page {
    /// The painted shape of a symbolic marker as (left, right), in page pixels.
    fn marker_shape(&self, id: &str) -> (f64, f64) {
        let marker_id = format!("{}::marker", self.element(id).id);
        let node = find_box(&self.boxes, &marker_id).unwrap_or_else(|| panic!("marker {id}"));
        let symbol = node
            .text_lines
            .iter()
            .find_map(|fragment| fragment.marker_symbol.as_ref())
            .unwrap_or_else(|| panic!("symbol {id}"));
        let left = node.x + symbol.x;
        (left, left + symbol.width)
    }
}

#[test]
fn outside_symbolic_markers_hang_off_the_start_edge_in_rtl() {
    // Chrome screenshot ink: ltr disc x 24..=28, rtl disc 771..=775, the mirror across the
    // 800px page; the same holds for a 32px square. The shape size follows the font's
    // ascent, which the deterministic measurer does not share, so the mirror is compared.
    let page = page(
        r#"<ul dir=rtl style="margin:0;padding:0 40px 0 0"><li id=r>abc</li></ul>
<ul style="margin:0;padding:0 0 0 40px"><li id=l>abc</li></ul>
<ul dir=rtl style="margin:0;padding:0 40px 0 0;list-style:square"><li id=q style="font-size:32px;line-height:40px">abc</li></ul>
<ul style="margin:0;padding:0 0 0 40px;list-style:square"><li id=p style="font-size:32px;line-height:40px">abc</li></ul>"#,
        "",
    );
    let mirror = |(left, right): (f64, f64)| (800.0 - right, 800.0 - left);
    assert_eq!(page.marker_shape("r"), mirror(page.marker_shape("l")));
    assert_eq!(page.marker_shape("q"), mirror(page.marker_shape("p")));
    for id in ["r", "q"] {
        assert!(
            page.layout_unresolved(id).is_empty(),
            "{id}: {:?}",
            page.layout_unresolved(id)
        );
    }
}

#[test]
fn boxes_an_unsupported_vertical_writing_mode_resizes_or_moves_are_reported() {
    // A vertical block is laid out: Chrome v 20x33.81 (the length of its line) and n below
    // it, and a and b at x 250 and 200 in the vertical container c. An inline vertical span
    // makes q 65 high in Chrome (dui 20). `fixed` has a declared size on both axes, so nothing
    // outside it changes.
    let main = page(
        r#"<div id=p style="width:300px"><div id=v style="writing-mode:vertical-rl">hello</div><div id=n style="height:10px"></div></div>
<div id=q>ab<span style="writing-mode:vertical-rl">hello</span>cd</div><div id=r>x</div>
<div id=c style="writing-mode:vertical-rl;width:300px;height:200px"><div id=a style="writing-mode:horizontal-tb;width:50px;height:20px"></div><div id=b style="writing-mode:initial;width:50px;height:20px"></div><div id=i style="writing-mode:horizontal-tb;position:absolute;left:10px;top:5px;width:5px;height:5px"></div></div>
"#,
        "",
    );
    let fixed = page(
        r#"<div id=w><div id=f style="writing-mode:vertical-rl;width:20px;height:60px">hello</div><div id=g>x</div></div>"#,
        "",
    );
    let reported = |id: &str| {
        main.layout_unresolved(id)
            .iter()
            .any(|reason| reason.starts_with("writingMode:"))
    };
    for id in ["q", "r"] {
        assert!(reported(id), "{id}: {:?}", main.layout_unresolved(id));
    }
    for id in ["v", "p", "n", "a", "b"] {
        assert!(!reported(id), "{id}: {:?}", main.layout_unresolved(id));
    }
    assert_eq!((main.rect("a").0, main.rect("b").0), (250.0, 200.0));
    let (_, _, width, height) = main.rect("v");
    assert_eq!(width, 20.0);
    assert_eq!(main.rect("n").1, height);
    assert!(!reported("i"), "{:?}", main.layout_unresolved("i"));
    for id in ["w", "g"] {
        let reasons = fixed.layout_unresolved(id);
        assert!(
            !reasons
                .iter()
                .any(|reason| reason.starts_with("writingMode:")),
            "{id}: {reasons:?}"
        );
    }
}

#[test]
fn text_in_a_flex_container_follows_its_inline_direction() {
    // Chrome, 300px wide, "abc" 28.8px: 0 for rtl flex-end, rtl row-reverse, rtl column
    // with align-items:flex-end and rtl row-reverse with space-between; 271.2 (the right
    // edge) for plain rtl and ltr row-reverse with space-between; 135.6 for space-around.
    let page = page(
        r#"<div id=a dir=rtl style="justify-content:flex-end">abc</div>
<div id=b dir=rtl style="flex-direction:row-reverse">abc</div>
<div id=c dir=rtl style="flex-direction:column;align-items:flex-end">abc</div>
<div id=d dir=rtl>abc</div>
<div id=e dir=rtl style="flex-direction:row-reverse;justify-content:space-between">abc</div>
<div id=f style="flex-direction:row-reverse;justify-content:space-between">abc</div>
<div id=g style="justify-content:space-around">abc</div>"#,
        "div{width:300px;display:flex}",
    );
    let x = |id: &str| page.pieces(id).first().map_or(f64::NAN, |(_, x)| *x);
    for id in ["a", "b", "c", "e"] {
        assert_eq!(x(id), 0.0, "{id}");
    }
    let right = x("d");
    assert!(right > 200.0, "{right}");
    assert_eq!(x("f"), right);
    assert!((x("g") - right / 2.0).abs() < 0.01, "{}", x("g"));
}

#[test]
fn the_table_direction_orders_the_cells_of_every_row() {
    // Chrome: in an ltr table an rtl row keeps a at 0 and b at 24 (after "aa"); in an rtl
    // table an ltr row has b at 0 and a at 12 (after "b").
    let page = page(
        r#"<table id=t style="border-spacing:0"><tr dir=rtl><td id=a style="padding:0">aa</td><td id=b style="padding:0">b</td></tr></table>
<table id=u dir=rtl style="border-spacing:0"><tbody dir=ltr><tr dir=ltr><td id=c style="padding:0">aa</td><td id=d style="padding:0">b</td></tr></tbody></table>"#,
        "",
    );
    let (a, b, c, d) = (
        page.rect("a"),
        page.rect("b"),
        page.rect("c"),
        page.rect("d"),
    );
    assert_eq!(a.0, page.rect("t").0);
    assert_eq!(b.0, a.0 + a.2);
    assert_eq!(d.0, page.rect("u").0);
    assert_eq!(c.0, d.0 + d.2);
}

#[test]
fn logical_floats_and_clears_follow_the_containing_block_direction() {
    // Chrome: an rtl float:inline-start in an ltr block is at x 0; an ltr float:inline-end
    // in an rtl block is at x 0; a float inside an rtl span in an ltr block is at x 0; an
    // rtl clear:inline-start below a 10px left and a 30px right float in ltr is at y 10.
    let page = page(
        r#"<div id=x style="width:300px;overflow:hidden"><div id=a dir=rtl style="float:inline-start;width:40px;height:10px"></div></div>
<div id=y dir=rtl style="width:300px;overflow:hidden"><div id=b dir=ltr style="float:inline-end;width:40px;height:10px"></div></div>
<div id=z style="width:300px;overflow:hidden"><span dir=rtl><div id=c style="float:inline-start;width:40px;height:10px"></div></span></div>
<div id=w style="width:300px;overflow:hidden"><div style="float:left;width:10px;height:10px"></div><div style="float:right;width:10px;height:30px"></div><div id=d dir=rtl style="clear:inline-start;height:10px"></div></div>"#,
        "",
    );
    assert_eq!(page.rect("a").0, page.rect("x").0);
    assert_eq!(page.rect("b").0, page.rect("y").0);
    assert_eq!(page.rect("c").0, page.rect("z").0);
    assert_eq!(page.rect("d").1 - page.rect("w").1, 10.0);
}

#[test]
fn an_important_inline_declaration_beats_a_later_normal_one_on_the_same_side() {
    // Chrome: a and b at x 4, c at 700 with margin-left 4px, d 4px high.
    let page = page(
        r#"<div id=a style="margin-left:4px !important;margin-left:9px;width:100px;height:10px"></div>
<div id=b style="margin-left:4px !important;margin-inline-start:9px;width:100px;height:10px"></div>
<div dir=rtl><div id=c style="margin-inline-end:4px !important;margin-left:9px;width:100px;height:10px"></div></div>
<div id=d style="height:4px !important;height:9px;width:10px"></div>"#,
        "",
    );
    assert_eq!(page.rect("a").0, 4.0);
    assert_eq!(page.rect("b").0, 4.0);
    assert_eq!(page.rect("c").0, 700.0);
    assert_eq!(page.style("c", P::MarginEnd), px(4.0).as_ref());
    assert_eq!(page.rect("d").3, 4.0);
}

#[test]
fn inline_logical_insets_and_border_widths_set_their_real_side() {
    // Chrome: s at x 696 (right 4px beats the stylesheet's 9px in rtl), t at -4 in ltr, b
    // 102px wide at x 698 with a 2px right border.
    let page = page(
        r#"<div dir=rtl><div id=s class=s style="inset-inline-start:4px;width:100px;height:10px"></div></div>
<div><div id=t class=s style="inset-inline-end:4px;width:100px;height:10px"></div></div>
<div dir=rtl><div id=b class=b style="border-inline-start-width:2px;width:100px;height:10px"></div></div>"#,
        ".s{position:relative;right:9px}.b{border-right:9px solid}",
    );
    assert_eq!(page.rect("s").0, 696.0);
    assert_eq!(page.rect("t").0, -4.0);
    assert_eq!(page.rect("b").0, 698.0);
    assert_eq!(page.rect("b").2, 102.0);
}

#[test]
fn an_rtl_component_root_sits_at_the_start_of_its_ltr_document() {
    // Chrome, the component mounted in an ltr body: the 160px rtl root is at x 0, and its
    // child at its right edge (x 60).
    let page = tsx(r#"export default function App() {
  return <div id="root" dir="rtl" style={{ width: 160, height: 20 }}>
    <div id="c" style={{ width: 100, height: 10 }} />
  </div>;
}
"#);
    assert_eq!(page.rect("root").0, 0.0);
    assert_eq!(page.rect("c").0, 60.0);
}

impl Page {
    fn text_lines(&self, id: &str) -> Vec<dui_layout::TextLineFragment> {
        let model_id = self.element(id).id.clone();
        find_box(&self.boxes, &model_id)
            .map(|node| node.text_lines.clone())
            .unwrap_or_default()
    }
}

#[test]
fn vertical_writing_modes_turn_their_blocks_and_lines() {
    let page = page(
        concat!(
            r#"<div id="r" class="v" style="writing-mode:vertical-rl"><div id="r1" class="p">Ab</div><div id="r2" class="w">xy</div></div>"#,
            r#"<div id="l" class="v" style="writing-mode:vertical-lr"><div id="l1" class="p">Ab</div><div id="l2" class="w">xy</div></div>"#,
            r#"<div id="s" class="v" style="writing-mode:sideways-lr"><div id="s1" class="p">Ab</div><div id="s2" class="w">xy</div></div>"#,
            r#"<div id="t" class="v" style="writing-mode:vertical-rl;margin-left:7px;direction:rtl"><div id="t1" class="p">Ab</div></div>"#,
            r#"<div style="height:50px"><div id="a" style="writing-mode:vertical-rl">Ab cd</div></div><span id="h" style="display:inline-block">Ab cd</span>"#,
        ),
        ".v{height:120px}.p{padding-top:6px;padding-left:10px}.w{width:30px}",
    );
    // Chrome 159 rectangles. Blocks stack from the right in vertical-rl and from the left
    // in vertical-lr and sideways-lr; a width is the block size.
    assert_eq!(page.rect("r"), (0.0, 0.0, 60.0, 120.0));
    assert_eq!(page.rect("r1"), (30.0, 0.0, 30.0, 120.0));
    assert_eq!(page.rect("r2"), (0.0, 0.0, 30.0, 120.0));
    assert_eq!(page.rect("l1"), (0.0, 120.0, 30.0, 120.0));
    assert_eq!(page.rect("l2"), (30.0, 120.0, 30.0, 120.0));
    assert_eq!(page.rect("s1"), (0.0, 240.0, 30.0, 120.0));
    assert_eq!(page.rect("s2"), (30.0, 240.0, 30.0, 120.0));
    assert_eq!(page.rect("t"), (7.0, 360.0, 30.0, 120.0));
    assert_eq!(page.rect("t1"), (7.0, 360.0, 30.0, 120.0));
    // An auto inline size is fit-content: the line's length.
    let (_, _, width, height) = page.rect("a");
    assert_eq!((width, height), (20.0, page.rect("h").2));
    for id in ["r", "r1", "l1", "s1", "t1", "a"] {
        assert!(
            page.layout_unresolved(id).is_empty(),
            "{id}: {:?}",
            page.layout_unresolved(id)
        );
    }
    // The line of r1 is at its block-start, the right side, below the 6px padding at the
    // line start; its glyphs turn clockwise. In sideways-lr the line starts at the bottom
    // and turns the other way.
    let line = &page.text_lines("r1")[0];
    assert_eq!(line.turn, Some(dui_layout::GlyphTurn::Clockwise));
    assert_eq!((line.x, line.y, line.width), (10.0, 6.0, 20.0));
    let line = &page.text_lines("s1")[0];
    assert_eq!(line.turn, Some(dui_layout::GlyphTurn::CounterClockwise));
    assert_eq!(line.x, 10.0);
    assert!((line.y + line.height - 120.0).abs() < 0.01, "{line:?}");
    // In rtl the line starts at the bottom, past the padding at the top.
    let line = &page.text_lines("t1")[0];
    assert!((line.y + line.height - 120.0).abs() < 0.01, "{line:?}");
}

/// The deterministic measurer with the upright cell Chrome gives Arial at 16px, its ascent
/// and descent, 14 and 3 once rounded, and the 8.9px advance of its digits and of `a`.
struct ArialCells(DeterministicTextMeasurer);

impl TextMeasurer for ArialCells {
    fn measure(&mut self, text: &str, style: &TextStyle, limit: Option<f64>) -> TextMeasure {
        let mut measure = self.0.measure(text, style, limit);
        if limit.is_none() {
            measure.width = 8.9 * text.chars().count() as f64;
        }
        measure
    }

    fn upright_advance(&mut self, _ch: char, _style: &TextStyle) -> Option<f64> {
        Some(17.0)
    }

    fn first_available_font_metrics(&mut self, _style: &TextStyle) -> Option<(f64, f64)> {
        Some((14.484375, 3.390625))
    }

    fn shaped_font_metrics(&mut self, _text: &str, _style: &TextStyle) -> Option<(f64, f64)> {
        Some((14.484375, 3.390625))
    }
}

#[test]
fn upright_characters_take_cells_of_the_vertical_advance() {
    let html = concat!(
        "<!doctype html><html><head><style>body{margin:0;font:16px/24px Arial}",
        "div{writing-mode:vertical-rl;height:120px}</style></head><body>",
        r#"<div id="u" style="text-orientation:upright">Ab x</div>"#,
        r#"<div id="m">Ab 国x</div></body></html>"#,
    );
    let page = document_measured(
        html,
        None,
        &mut ArialCells(DeterministicTextMeasurer::default()),
    );
    // Chrome 159: each upright character of Arial 16px takes a 17px cell down the line.
    let cells: Vec<(String, f64, f64)> = page
        .text_lines("u")
        .iter()
        .map(|line| (line.text.clone(), line.y, line.height))
        .collect();
    let expected = [("A", 0.0), ("b", 17.0), (" ", 34.0), ("x", 51.0)];
    assert_eq!(cells.len(), expected.len(), "{cells:?}");
    for ((text, y, height), (want, top)) in cells.iter().zip(expected) {
        assert_eq!(text, want);
        assert!(
            (y - top).abs() < 1e-9 && (height - 17.0).abs() < 1e-9,
            "{cells:?}"
        );
    }
    // Chrome's cells span 4 to 21 across the 24px line: the font's 14px ascent and 3px
    // descent under 3px of leading on the right, its over side.
    for line in page.text_lines("u") {
        assert!((line.x + line.width / 2.0 - 12.5).abs() < 0.01, "{line:?}");
    }
    // With text-orientation mixed only the ideograph stands, after the sideways "Ab ".
    let lines = page.text_lines("m");
    let ideograph = lines.iter().find(|line| line.text == "国").expect("国");
    assert!((ideograph.height - 17.0).abs() < 0.01, "{ideograph:?}");
    assert!((ideograph.y - lines[0].height).abs() < 0.01, "{lines:?}");
    assert!(
        page.layout_unresolved("u").is_empty(),
        "{:?}",
        page.layout_unresolved("u")
    );
    // A measurer that does not know the vertical advance keeps the horizontal one and says so.
    let page = document(html, None);
    assert!(
        page.layout_unresolved("u")
            .iter()
            .any(|reason| reason.starts_with("verticalGlyphOrientation:")),
        "{:?}",
        page.layout_unresolved("u")
    );
}

#[test]
fn combined_text_is_set_across_one_cell_of_the_line() {
    let html = concat!(
        "<!doctype html><html><head><style>body{margin:0;font:16px/24px Arial}",
        "div{writing-mode:vertical-rl;height:120px}.c{text-combine-upright:all}</style></head>",
        r#"<body><div id="d"><span id="c" class="c">12</span>x<span id="e" class="c">1</span></div>"#,
        r#"<div id="f" class="c">ab</div><div id="g" style="text-combine-upright:digits 2">"#,
        r#"<span id="h">12</span></div></body></html>"#,
    );
    let page = document_measured(
        html,
        None,
        &mut ArialCells(DeterministicTextMeasurer::default()),
    );
    // Chrome 159: each combined box is one em down the line, the next text after it.
    let (_, y, _, height) = page.rect("c");
    assert_eq!((y, height), (0.0, 16.0));
    // Chrome's "x" is 8px; this measurer's is 8.9px.
    assert!((page.rect("e").1 - (16.0 + 8.9)).abs() < 1e-9);
    // "12" is 17.8px wide, more than 1.1em: squeezed to 17.6px, centred on the line's
    // text, which Chrome puts from 4 to 21 across the 24px line.
    let line = &page.text_lines("c")[0];
    assert_eq!(line.text, "12");
    assert_eq!(line.turn, None);
    let squeeze = line.squeeze.expect("squeezed");
    assert!((squeeze - 17.6 / 17.8).abs() < 1e-9, "{line:?}");
    assert!((line.width - 17.6).abs() < 1e-9, "{line:?}");
    let left = page.rect("c").0 + line.x;
    assert!((left - 3.7).abs() < 0.01, "{line:?}");
    // One digit fits, so it is centred unsqueezed.
    let line = &page.text_lines("e")[0];
    assert_eq!(line.squeeze, None);
    assert!((page.rect("e").0 + line.x - 8.05).abs() < 0.01, "{line:?}");
    assert!(
        page.layout_unresolved("c").is_empty(),
        "{:?}",
        page.layout_unresolved("c")
    );
    // Text straight in a block and `digits` are not combined here, and say so.
    for (id, reason) in [
        ("f", "combinedUprightText: only"),
        ("h", "combinedUprightText: `digits`"),
    ] {
        assert!(
            page.layout_unresolved(id)
                .iter()
                .any(|known| known.starts_with(reason)),
            "{id}: {:?}",
            page.layout_unresolved(id)
        );
    }
}
