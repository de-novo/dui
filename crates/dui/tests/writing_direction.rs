//! Direction and writing mode of static HTML pages: the `dir` attribute, `bdi`, inline and
//! stylesheet `direction`, and logical properties resolved by the element's own proven
//! writing mode. Expected values were measured in Chrome 159 (headless shell,
//! `getComputedStyle` and `getBoundingClientRect`, 800x600 viewport).

use dui_core::source_model::{self as sm, LengthUnit, Node, StyleProperty as P, StyleValue};
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use dui_lang_html::extract_with_assets;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use std::fs;

struct Page {
    model: sm::SourceModel,
    boxes: BoxNode,
}

fn page(body: &str, css: &str) -> Page {
    let dir = tempfile::tempdir().expect("dir");
    fs::write(
        dir.path().join("index.html"),
        format!(
            "<!doctype html><html><head><style>body{{margin:0;font:16px/20px Arial}}{css}</style></head><body>{body}</body></html>"
        ),
    )
    .expect("index.html");
    let extraction =
        extract_with_assets(dir.path(), std::path::Path::new("index.html")).expect("extract");
    let expanded = expand_model(
        &extraction.model,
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
        &mut DeterministicTextMeasurer::default(),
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
fn vertical_writing_modes_map_axes_and_report_what_layout_cannot_draw() {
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
    // The spacing vocabulary has no left and right side in a vertical mode.
    assert!(
        matches!(page.style("w", P::MarginTop), Some(StyleValue::Unresolved { reason, .. }) if reason.contains("vertical-rl")),
        "{:?}",
        page.style("w", P::MarginTop)
    );
    assert!(
        page.layout_unresolved("v")
            .iter()
            .any(|reason| reason.starts_with("writingMode:")),
        "{:?}",
        page.layout_unresolved("v")
    );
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
        ),
        ".abs{position:relative;width:300px;height:30px}.a{position:absolute;width:20px;height:20px}",
    );
    // Chrome: l1 0,20 and l2 0,2 (a declared top), l3 0,20.
    assert_eq!(page.rect("l1"), (0.0, 20.0, 20.0, 20.0));
    assert_eq!(page.rect("l2"), (0.0, 2.0, 20.0, 20.0));
    assert_eq!(page.rect("l3"), (0.0, 20.0, 300.0, 20.0));
    // Chrome places m1 at 280,50 below the split line; that split is not laid out.
    assert_eq!(page.rect("m1").0, 280.0);
    assert!(
        page.layout_unresolved("m1")
            .iter()
            .any(|reason| reason.starts_with("top: the static position")),
        "{:?}",
        page.layout_unresolved("m1")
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
