//! Where an inline element without content stands: a line without height that nothing else
//! sees (CSS 2.1 §9.4.2).
//!
//! Every number is the `getBoundingClientRect()` of Chrome 159.0.8154.112 on Linux at 390x844
//! and 1440x920 (2026-12-30, #2762). The two sizes differ only in `x`.

use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use dui_lang_html::extract_with_assets;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};

/// A page, the corner of `#t` at 390 px, its `x` at 1440 px and the height of `#m`.
type Case = (&'static str, &'static str, (f64, f64), f64, f64);

#[rustfmt::skip]
const CASES: &[Case] = &[
    ("plain", "<main id=m style=''><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("space", "<main id=m style=''><div style='height:100px'></div> <span id=t></span> <div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("inside_space", "<main id=m style=''><div style='height:100px'></div><span id=t> </span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("nested", "<main id=m style=''><div style='height:100px'></div><span id=t><b id=n></b></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("two", "<main id=m style=''><div style='height:100px'></div><span id=n></span><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("margins", "<main id=m style=''><div style='height:100px;margin-bottom:30px'></div><span id=t></span><div style='height:100px;margin-top:50px'></div></main>", (0.0, 130.0), 0.0, 250.0),
    ("margin_above", "<main id=m style=''><div style='height:100px;margin-bottom:30px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 130.0), 0.0, 230.0),
    ("margin_below", "<main id=m style=''><div style='height:100px'></div><span id=t></span><div style='height:100px;margin-top:50px'></div></main>", (0.0, 100.0), 0.0, 250.0),
    ("first", "<main id=m><span id=t></span><div style='height:100px'></div></main>", (0.0, 0.0), 0.0, 100.0),
    ("first_margin", "<main id=m><span id=t></span><div style='height:100px;margin-top:50px'></div></main>", (0.0, 50.0), 0.0, 100.0),
    ("last", "<main id=m><div style='height:100px'></div><span id=t></span></main>", (0.0, 100.0), 0.0, 100.0),
    ("last_margin", "<main id=m><div style='height:100px;margin-bottom:30px'></div><span id=t></span></main><p id=after style='margin:0'>x</p>", (0.0, 130.0), 0.0, 100.0),
    ("only", "<main id=m><span id=t></span></main>", (0.0, 0.0), 0.0, 0.0),
    ("only_margins", "<main id=m style='margin:20px 0'><span id=t></span></main>", (0.0, 20.0), 0.0, 0.0),
    ("centered", "<main id=m style='text-align:center'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (195.0, 100.0), 720.0, 200.0),
    ("right", "<main id=m style='text-align:right'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (390.0, 100.0), 1440.0, 200.0),
    ("justified", "<main id=m style='text-align:justify'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("rtl", "<main id=m style='direction:rtl'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (390.0, 100.0), 1440.0, 200.0),
    ("indent", "<main id=m style='text-indent:40px'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("first_indent", "<main id=m style='text-indent:40px'><span id=t></span><div style='height:100px'></div></main>", (40.0, 0.0), 40.0, 100.0),
    ("padding", "<main id=m style='padding:7px 11px'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (11.0, 107.0), 11.0, 214.0),
    ("line_height", "<main id=m style='line-height:60px'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("font", "<main id=m style=''><div style='height:100px'></div><span id=t style='font-size:40px'></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("relative", "<main id=m style=''><div style='height:100px'></div><span id=t style='position:relative;left:5px;top:6px'></span><div style='height:100px'></div></main>", (5.0, 106.0), 5.0, 200.0),
    ("raised", "<main id=m style=''><div style='height:100px'></div><span id=t style='vertical-align:10px'></span><div style='height:100px'></div></main>", (0.0, 90.0), 0.0, 200.0),
    ("margin_y", "<main id=m style=''><div style='height:100px'></div><span id=t style='margin:9px 0'></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("float_left", "<main id=m><div style='height:100px'></div><div style='float:left;width:60px;height:60px'></div><span id=t></span><div style='height:100px'></div></main>", (60.0, 100.0), 60.0, 200.0),
    ("anchor", "<main id=m style=''><div style='height:100px'></div><a id=t name=x></a><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("pre", "<main id=m style='white-space:pre'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("before_abs", "<main id=m style=''><div style='height:100px'></div><span id=t></span><i id=n style='position:absolute'>a</i><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("after_abs", "<main id=m style=''><div style='height:100px'></div><i id=n style='position:absolute'>a</i><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("abs_inside", "<main id=m style=''><div style='height:100px'></div><span id=t><i id=n style='position:absolute'>a</i></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("flex_item", "<main id=m style='display:flex;align-items:center;height:80px'><div id=n><span id=t></span></div></main>", (0.0, 40.0), 0.0, 80.0),
    ("li_block", "<main id=m><ul style='margin:0;padding:0 0 0 40px'><li id=n><span id=t></span><div style='height:100px'></div></li></ul></main>", (40.0, 0.0), 40.0, 100.0),
    ("td", "<main id=m><table style='border-spacing:0'><tr><td id=n style='padding:0'><span id=t></span></td><td style='padding:0;height:50px'>x</td></tr></table></main>", (0.0, 25.0), 0.0, 50.0),
    ("align_top", "<main id=m style=''><div style='height:100px'></div><span id=t style='vertical-align:top'></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("align_sub", "<main id=m style=''><div style='height:100px'></div><span id=t style='vertical-align:sub'></span><div style='height:100px'></div></main>", (0.0, 104.1875), 0.0, 200.0),
    ("align_bottom", "<main id=m style=''><div style='height:100px'></div><span id=t style='vertical-align:bottom'></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("align_super", "<main id=m style=''><div style='height:100px'></div><span id=t style='vertical-align:super'></span><div style='height:100px'></div></main>", (0.0, 93.671875), 0.0, 200.0),
    ("comment_break", "<main id=m style='white-space:pre-line'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
    ("first_line", "<style>#m::first-line{font-size:40px}</style><main id=m><span id=t></span><div style='height:50px'></div>text</main>", (0.0, 0.0), 0.0, 70.0),
    ("padding_y", "<main id=m style=''><div style='height:100px'></div><span id=t style='padding:3px 0'></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 200.0),
];

/// The same in columns: a box without height stays in the column before a break.
#[rustfmt::skip]
const COLUMNS: &[Case] = &[
    ("span_mid", "<main id=m style='column-count:2'><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 100.0),
    ("div_mid", "<main id=m style='column-count:2'><div style='height:100px'></div><div id=t></div><div style='height:100px'></div></main>", (0.0, 100.0), 0.0, 100.0),
    ("nested_span", "<main id=m style='column-count:2'><div><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></div></main>", (0.0, 100.0), 0.0, 100.0),
    ("span_first", "<main id=m style='column-count:2'><span id=t></span><div style='height:100px'></div><div style='height:100px'></div></main>", (0.0, 0.0), 0.0, 100.0),
    ("span_last", "<main id=m style='column-count:2'><div style='height:100px'></div><div style='height:100px'></div><span id=t></span></main>", (203.0, 100.0), 728.0, 100.0),
    ("span_forced", "<main id=m style='column-count:2'><div style='height:100px'></div><span id=t></span><div style='height:100px;break-before:column'></div></main>", (0.0, 100.0), 0.0, 100.0),
    ("span_after_forced", "<main id=m style='column-count:2'><div style='height:100px;break-after:column'></div><span id=t></span><div style='height:100px'></div></main>", (203.0, 0.0), 728.0, 100.0),
    ("span_margin", "<main id=m style='column-count:2'><div style='height:100px'></div><span id=t></span><div style='height:100px;margin-top:20px'></div></main>", (0.0, 100.0), 0.0, 110.0),
    ("span_margin_above", "<main id=m style='column-count:2'><div style='height:100px;margin-bottom:20px'></div><span id=t></span><div style='height:100px'></div></main>", (203.0, 0.0), 728.0, 110.0),
    ("span_inside", "<main id=m style='column-count:2'><div style='height:50px'></div><span id=t></span><div style='height:50px'></div><div style='height:100px'></div></main>", (0.0, 50.0), 0.0, 100.0),
    ("span_second", "<main id=m style='column-count:2'><div style='height:100px'></div><div style='height:50px'></div><span id=t></span><div style='height:50px'></div></main>", (203.0, 50.0), 728.0, 100.0),
    ("div_margin", "<main id=m style='column-count:2'><div style='height:100px;margin-bottom:20px'></div><div id=t></div><div style='height:100px'></div></main>", (203.0, 0.0), 728.0, 110.0),
    ("span_between_three", "<main id=m style='column-count:2;column-count:3'><div style='height:100px'></div><div style='height:100px'></div><span id=t></span><div style='height:100px'></div></main>", (135.328125, 100.0), 485.328125, 100.0),
    ("only", "<main id=m style='column-count:2'><span id=t></span></main>", (0.0, 0.0), 0.0, 0.0),
];

/// The boxes of the page and its model, where an `id` attribute names each element.
fn lay_out(body: &str, (width, height): (f64, f64)) -> (sm::SourceModel, BoxNode) {
    let dir = tempfile::tempdir().expect("a directory");
    let text = format!(
        "<!doctype html><html><head><title>Page</title><style>
        body{{margin:0;font:16px/20px sans-serif}}</style></head><body>{body}</body></html>"
    );
    std::fs::write(dir.path().join("index.html"), text).expect("the page");
    let model = extract_with_assets(dir.path(), "index.html".as_ref())
        .expect("extract")
        .model;
    let component = "index.html#document";
    let options = ExpandOptions {
        component: component.into(),
        values: InputValues::default(),
        viewport: Some(Viewport {
            width,
            height: Some(height),
            initial_font_size: 16.0,
            color_scheme: None,
            media: MediaEnvironment::default(),
        }),
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: Default::default(),
    };
    let model = expand_model(&model, &options).expect("expand").model;
    let input = LayoutInput {
        component: component.into(),
        width,
        height,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let tree =
        layout_model(&model, &input, &mut DeterministicTextMeasurer::default()).expect("layout");
    (model, tree.root)
}

fn box_of<'a>(model: &sm::SourceModel, root: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    fn element<'a>(node: &'a sm::Node, id: &str) -> Option<&'a sm::Element> {
        let own = match node {
            sm::Node::Element(element) => Some(element),
            _ => None,
        };
        let named = |element: &&sm::Element| matches!(element.props.get("id"), Some(sm::Expr::Literal { value }) if value == id);
        own.filter(named)
            .or_else(|| node.children().iter().find_map(|child| element(child, id)))
    }
    fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
        (node.id == id)
            .then_some(node)
            .or_else(|| node.children.iter().find_map(|child| find(child, id)))
    }
    let id = &element(&model.components[0].root, id).expect(id).id;
    find(root, id)
}

/// Lays out each page at both sizes and compares the empty box and the height of the page.
fn compare(cases: &[Case]) {
    let mut wrong = Vec::new();
    for (name, body, (x, y), wide_x, main_height) in cases {
        for (size, x) in [((390.0, 844.0), *x), ((1440.0, 920.0), *wide_x)] {
            let (model, root) = lay_out(body, size);
            let mut check = |id: &str, expected: [Option<f64>; 4]| {
                let Some(node) = box_of(&model, &root, id) else {
                    wrong.push(format!("{name} {}: #{id} has no box", size.0));
                    return;
                };
                let got = [node.x, node.y, node.width, node.height];
                let same = |(got, expected): (&f64, &Option<f64>)| {
                    expected.is_none_or(|expected| (got - expected).abs() <= 0.02)
                };
                if !got.iter().zip(&expected).all(same) || !node.unresolved.is_empty() {
                    wrong.push(format!(
                        "{name} {}: #{id} is {got:?} and not {expected:?} {:?}",
                        size.0, node.unresolved
                    ));
                }
            };
            // A block has the width of its column.
            let width = (!body.contains("<div id=t")).then_some(0.0);
            check("t", [Some(x), Some(*y), width, Some(0.0)]);
            if matches!(*name, "nested" | "two") {
                check("n", [Some(x), Some(*y), Some(0.0), Some(0.0)]);
            }
            check("m", [None, None, None, Some(*main_height)]);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_empty_inline_box_stands_on_a_line_without_height() {
    compare(CASES);
}

#[test]
fn a_box_without_height_stays_in_the_column_before_a_break() {
    compare(COLUMNS);
}

/// An inline box around a block has a part without height before and after it (CSS 2.1
/// §9.2.1.1). They add nothing to the rectangle, which is the one of the block between them.
#[test]
fn a_drawn_inline_box_around_a_block_has_the_area_of_the_block() {
    let block = "<div style='height:20px'></div>";
    let cases = [
        ("one", "", block.to_owned(), "", (0.0, 20.0)),
        ("two", "", format!("{block}{block}"), "", (0.0, 40.0)),
        (
            "between",
            "<div style='height:100px'></div>",
            block.to_owned(),
            "<div style='height:100px'></div>",
            (100.0, 20.0),
        ),
        (
            "margins",
            "<div style='height:100px;margin-bottom:30px'></div>",
            "<div style='height:20px;margin-top:10px'></div>".to_owned(),
            "",
            (130.0, 20.0),
        ),
    ];
    for size in [(390.0, 844.0), (1440.0, 920.0)] {
        for (name, before, inside, after, (y, height)) in &cases {
            let (model, root) = lay_out(
                &format!(
                    "<main style='width:200px'>{before}<span id=t style='outline:4px solid red'>\
                     {inside}</span>{after}</main>"
                ),
                size,
            );
            let node = box_of(&model, &root, "t").expect(name);
            assert_eq!(
                (node.x, node.y, node.width, node.height),
                (0.0, *y, 200.0, *height),
                "{name}"
            );
        }
    }
}
