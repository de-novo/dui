//! CSS Shapes 1 float areas from an image or a gradient (`wrapShape` with an image value,
//! `wrapShapeImageThreshold`). The rows follow Chrome 161: a line beside a float takes the
//! union of the pixel rows in its band.

use super::*;
use sm::StyleProperty as P;

fn value(json: &str) -> sm::StyleValue {
    serde_json::from_str(json).expect("a style value")
}

/// A 200px container whose first child is a 100x100 left float with `float_style`, and
/// 12px lines of text.
fn wrapped(float_style: Vec<sm::StyleDeclaration>) -> BoxTree {
    wrapped_tag("div", float_style)
}

fn wrapped_tag(tag: &str, float_style: Vec<sm::StyleDeclaration>) -> BoxTree {
    let mut float = element("f", tag, vec![]);
    float.style.extend([
        declaration(P::Float, keyword("left")),
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
    ]);
    float.style.extend(float_style);
    let paragraph = element("p", "p", vec![text("t", &vec!["aa"; 60].join(" "))]);
    let mut root = element(
        "root",
        "div",
        vec![sm::Node::Element(float), sm::Node::Element(paragraph)],
    );
    root.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(12.0)),
    ]);
    layout_test_tree(root)
}

fn starts(tree: &BoxTree, count: usize) -> Vec<f64> {
    box_by_id(tree, "p")
        .text_lines
        .iter()
        .take(count)
        .map(|line| line.x)
        .collect()
}

/// A picture of `size` pixels whose pixel `(x, y)` is opaque when `x < size - y`.
fn triangle(size: usize) -> String {
    let mut bytes = Vec::new();
    for y in 0..size {
        bytes.extend((0..size).map(|x| if x < size - y { 255u8 } else { 0 }));
    }
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let bits = chunk.iter().enumerate().fold(0u32, |bits, (index, byte)| {
            bits | u32::from(*byte) << (16 - 8 * index)
        });
        for index in 0..4 {
            out.push(if index <= chunk.len() {
                ABC[(bits >> (18 - 6 * index) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    format!(
        r#"{{"kind":"image","paint":{{"kind":"image","reference":{{"kind":"asset","asset":"asset-a.png","sha256":"a","bytes":1,"alpha":{{"width":{size},"height":{size},"values":"{out}"}}}}}}}}"#
    )
}

#[test]
fn lines_beside_a_gradient_start_where_its_alpha_ends() {
    let gradient = value(
        r##"{"kind":"image","paint":{"kind":"linearGradient","angle":90,"stops":[{"color":"#000000","start":{"value":30,"unit":"percent"}},{"color":"#00000000","start":{"value":30,"unit":"percent"}}]}}"##,
    );
    let tree = wrapped(vec![declaration(P::WrapShape, gradient)]);
    assert_eq!(starts(&tree, 3), vec![30.0, 30.0, 30.0]);
}

#[test]
fn lines_beside_a_picture_follow_its_alpha_rows_and_the_threshold() {
    let tree = wrapped(vec![declaration(P::WrapShape, value(&triangle(100)))]);
    assert_eq!(starts(&tree, 4), vec![100.0, 88.0, 76.0, 64.0]);
    // No alpha is above a threshold of 1, so the lines take the whole width.
    let tree = wrapped(vec![
        declaration(P::WrapShape, value(&triangle(100))),
        declaration(
            P::WrapShapeImageThreshold,
            sm::StyleValue::Number { value: 1.0 },
        ),
    ]);
    assert_eq!(starts(&tree, 2), vec![0.0, 0.0]);
}

#[test]
fn a_picture_without_its_alpha_is_reported_and_keeps_the_margin_box() {
    let image = value(
        r#"{"kind":"image","paint":{"kind":"image","reference":{"kind":"asset","asset":"asset-a.png","sha256":"a","bytes":1}}}"#,
    );
    let tree = wrapped(vec![declaration(P::WrapShape, image)]);
    assert_eq!(starts(&tree, 2), vec![100.0, 100.0]);
    let float = box_by_id(&tree, "f");
    assert!(
        float
            .unresolved
            .iter()
            .any(|reason| reason.contains("alpha")),
        "{:?}",
        float.unresolved
    );
}

#[test]
fn a_floated_image_uses_its_natural_alpha_only_at_matching_size() {
    let styled = |size| {
        vec![
            declaration(P::WrapShape, value(&triangle(size))),
            declaration(P::WrapShapeMargin, px(10.0)),
            declaration(
                P::WrapShapeImageThreshold,
                sm::StyleValue::Number { value: 0.5 },
            ),
        ]
    };
    let natural = wrapped_tag("img", styled(100));
    assert_eq!(starts(&natural, 4), vec![100.0, 100.0, 90.0, 78.0]);
    let scaled = wrapped_tag("img", styled(50));
    assert_eq!(starts(&scaled, 4), vec![100.0; 4]);
    assert!(
        box_by_id(&scaled, "f")
            .unresolved
            .iter()
            .any(|reason| reason.contains("unscaled"))
    );
}
