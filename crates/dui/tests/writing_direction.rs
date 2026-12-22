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
