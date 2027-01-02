//! CSS Shapes 1 float areas (`wrapShape`, `wrapShapeMargin`). Expected values were measured
//! in Chrome 159 with `font: 10px/12px monospace`, `letter-spacing: -0.822px` and
//! `word-spacing: -2.4px`, which give every ASCII glyph the deterministic measurer's 0.52em
//! advance and a space its 2.8px. Chrome floors line offsets to 1/64 px, so the expected
//! starts are up to 0.016px below the exact edges.

use super::*;
use sm::StyleProperty as P;

fn shape(json: &str) -> sm::StyleValue {
    serde_json::from_str(json).expect("a wrap shape value")
}

const CIRCLE: &str = r#"{"kind":"clipShape","clips":[{"shape":{"circle":{"radius":{"value":50,"unit":"percent"}}},"referenceBox":"marginBox"}]}"#;

fn words(count: usize, word: &str) -> String {
    vec![word; count].join(" ")
}

/// A `width`-wide container whose first child is a 100x100 float with `float_style`.
fn wrapped(width: f64, side: &str, float_style: Vec<sm::StyleDeclaration>, text: &str) -> BoxTree {
    wrapped_at(12.0, width, side, float_style, text)
}

/// `wrapped` with lines `line_height` tall.
fn wrapped_at(
    line_height: f64,
    width: f64,
    side: &str,
    float_style: Vec<sm::StyleDeclaration>,
    text: &str,
) -> BoxTree {
    let mut float = element("f", "div", vec![]);
    float.style.extend([
        declaration(P::Float, keyword(side)),
        declaration(P::Width, px(100.0)),
        declaration(P::Height, px(100.0)),
    ]);
    float.style.extend(float_style);
    let paragraph = element("p", "p", vec![self::text("t", text)]);
    let mut root = element(
        "root",
        "div",
        vec![sm::Node::Element(float), sm::Node::Element(paragraph)],
    );
    root.style.extend([
        declaration(P::Width, px(width)),
        declaration(P::FontSize, px(10.0)),
        declaration(P::LineHeight, px(line_height)),
    ]);
    layout_test_tree(root)
}

/// Each text line's left edge, top and width relative to the container.
fn lines(tree: &BoxTree) -> Vec<(f64, f64, f64)> {
    let root = box_by_id(tree, "p");
    root.text_lines
        .iter()
        .map(|line| (line.x, line.y, line.width))
        .collect()
}

fn assert_starts(tree: &BoxTree, expected: &[f64], tolerance: f64) {
    let actual: Vec<f64> = lines(tree).iter().map(|line| line.0).collect();
    assert!(
        actual.len() >= expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() <= tolerance),
        "expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn lines_beside_a_circle_start_at_its_edge_within_their_own_band() {
    let tree = wrapped(
        200.0,
        "left",
        vec![declaration(P::WrapShape, shape(CIRCLE))],
        &words(66, "aa"),
    );
    assert_starts(
        &tree,
        &[82.48, 92.7, 98.0, 99.95, 100.0, 98.98, 94.89, 86.66, 69.59],
        0.02,
    );
}

#[test]
fn a_polygon_edge_and_its_margin_distance_shape_the_lines() {
    let triangle = r#"{"kind":"clipShape","clips":[{"shape":{"polygon":{"points":[{"x":{"value":0,"unit":"px"},"y":{"value":0,"unit":"px"}},{"x":{"value":100,"unit":"percent"},"y":{"value":0,"unit":"px"}},{"x":{"value":0,"unit":"px"},"y":{"value":100,"unit":"percent"}}]}},"referenceBox":"marginBox"}]}"#;
    let tree = wrapped(
        200.0,
        "left",
        vec![declaration(P::WrapShape, shape(triangle))],
        &words(66, "aa"),
    );
    assert_starts(&tree, &[100.0, 88.0, 76.0, 64.0, 52.0, 40.0, 28.0], 0.02);
    // The margin shape of a polygon is the polygon swept by a disc; it is clipped to the
    // margin box, so the first lines stay at 100.
    let tree = wrapped(
        200.0,
        "left",
        vec![
            declaration(P::WrapShape, shape(triangle)),
            declaration(P::WrapShapeMargin, px(10.0)),
        ],
        &words(66, "aa"),
    );
    assert_starts(
        &tree,
        &[100.0, 100.0, 90.14, 78.14, 66.14, 54.14, 42.14, 30.14],
        0.02,
    );
    // A square grown by a margin gets round corners.
    let square = r#"{"kind":"clipShape","clips":[{"shape":{"polygon":{"points":[{"x":{"value":0,"unit":"px"},"y":{"value":20,"unit":"px"}},{"x":{"value":40,"unit":"px"},"y":{"value":20,"unit":"px"}},{"x":{"value":40,"unit":"px"},"y":{"value":60,"unit":"px"}},{"x":{"value":0,"unit":"px"},"y":{"value":60,"unit":"px"}}]}},"referenceBox":"marginBox"}]}"#;
    let tree = wrapped(
        200.0,
        "left",
        vec![
            declaration(P::WrapShape, shape(square)),
            declaration(P::WrapShapeMargin, px(10.0)),
        ],
        &words(66, "aa"),
    );
    assert_starts(&tree, &[46.0, 50.0, 50.0, 50.0, 50.0, 50.0], 0.02);
}

#[test]
fn ellipse_and_circle_margins_grow_the_radii() {
    let ellipse = r#"{"kind":"clipShape","clips":[{"shape":{"ellipse":{"radiusX":{"value":30,"unit":"percent"},"radiusY":{"value":40,"unit":"percent"}}},"referenceBox":"marginBox"}]}"#;
    let tree = wrapped(
        200.0,
        "left",
        vec![
            declaration(P::WrapShape, shape(ellipse)),
            declaration(P::WrapShapeMargin, px(5.0)),
        ],
        &words(66, "aa"),
    );
    assert_starts(
        &tree,
        &[68.73, 78.56, 83.25, 84.95, 85.0, 84.11, 80.53, 72.92],
        0.02,
    );
    let offset = r#"{"kind":"clipShape","clips":[{"shape":{"circle":{"radius":{"value":40,"unit":"px"},"center":{"x":{"alignment":0,"offset":{"value":20,"unit":"px"}},"y":{"alignment":0,"offset":{"value":50,"unit":"px"}}}}},"referenceBox":"marginBox"}]}"#;
    let tree = wrapped(
        200.0,
        "left",
        vec![
            declaration(P::WrapShape, shape(offset)),
            declaration(P::WrapShapeMargin, px(30.0)),
        ],
        &words(66, "aa"),
    );
    assert_starts(
        &tree,
        &[78.78, 84.98, 88.58, 89.97, 90.0, 89.28, 86.44, 81.19],
        0.02,
    );
}

#[test]
fn a_right_float_inset_with_round_corners_narrows_only_the_lines_it_reaches() {
    let inset = r#"{"kind":"clipShape","clips":[{"shape":{"inset":{"top":{"value":10,"unit":"px"},"right":{"value":20,"unit":"px"},"bottom":{"value":30,"unit":"px"},"left":{"value":40,"unit":"px"},"round":{"topLeft":{"x":{"value":10,"unit":"px"},"y":{"value":10,"unit":"px"}},"topRight":{"x":{"value":10,"unit":"px"},"y":{"value":10,"unit":"px"}},"bottomRight":{"x":{"value":10,"unit":"px"},"y":{"value":10,"unit":"px"}},"bottomLeft":{"x":{"value":10,"unit":"px"},"y":{"value":10,"unit":"px"}}}}},"referenceBox":"marginBox"}]}"#;
    let tree = wrapped(
        200.0,
        "right",
        vec![declaration(P::WrapShape, shape(inset))],
        &words(100, "aa"),
    );
    let widths: Vec<f64> = lines(&tree).iter().map(|line| line.2).collect();
    let expected = [
        142.36, 129.17, 129.17, 129.17, 129.17, 129.17, 195.14, 195.14,
    ];
    assert!(
        widths
            .iter()
            .zip(expected)
            .all(|(a, e)| (a - e).abs() < 0.1),
        "expected {expected:?}, got {widths:?}"
    );
}

#[test]
fn box_keywords_keep_the_border_radius_of_the_element() {
    // content-box of a float with a 5px border, 5px padding and 10px margin.
    let mut float_style = vec![
        declaration(
            P::WrapShape,
            shape(
                r#"{"kind":"clipShape","clips":[{"shape":{"box":"contentBox"},"referenceBox":"contentBox"}]}"#,
            ),
        ),
        declaration(P::Width, px(60.0)),
        declaration(P::Height, px(60.0)),
    ];
    for property in [P::MarginTop, P::MarginEnd, P::MarginBottom, P::MarginStart] {
        float_style.push(declaration(property, px(10.0)));
    }
    for property in [
        P::PaddingTop,
        P::PaddingEnd,
        P::PaddingBottom,
        P::PaddingStart,
    ] {
        float_style.push(declaration(property, px(5.0)));
    }
    for (width, style) in [
        (P::BorderTopWidth, P::BorderTopStyle),
        (P::BorderRightWidth, P::BorderRightStyle),
        (P::BorderBottomWidth, P::BorderBottomStyle),
        (P::BorderLeftWidth, P::BorderLeftStyle),
    ] {
        float_style.push(declaration(width, px(5.0)));
        float_style.push(declaration(style, keyword("solid")));
    }
    let tree = wrapped(200.0, "left", float_style, &words(49, "aa"));
    assert_starts(&tree, &[0.0, 80.0, 80.0, 80.0, 80.0], 0.02);
    // The content box of a 60px box inside a 10px border and 10px padding keeps the 40px
    // top-right radius in Chrome instead of shrinking it by the border and padding.
    let mut float_style = vec![
        declaration(
            P::WrapShape,
            shape(
                r#"{"kind":"clipShape","clips":[{"shape":{"box":"contentBox"},"referenceBox":"contentBox"}]}"#,
            ),
        ),
        declaration(P::Width, px(60.0)),
        declaration(P::Height, px(60.0)),
        declaration(P::BorderTopRightRadius, px(40.0)),
    ];
    for property in [
        P::PaddingTop,
        P::PaddingEnd,
        P::PaddingBottom,
        P::PaddingStart,
    ] {
        float_style.push(declaration(property, px(10.0)));
    }
    for (width, style) in [
        (P::BorderTopWidth, P::BorderTopStyle),
        (P::BorderRightWidth, P::BorderRightStyle),
        (P::BorderBottomWidth, P::BorderBottomStyle),
        (P::BorderLeftWidth, P::BorderLeftStyle),
    ] {
        float_style.push(declaration(width, px(10.0)));
        float_style.push(declaration(style, keyword("solid")));
    }
    let tree = wrapped(200.0, "left", float_style, &words(66, "aa"));
    assert_starts(&tree, &[0.0, 57.42, 72.0, 78.16, 80.0, 80.0, 80.0], 0.02);
}

#[test]
fn a_line_that_does_not_fit_moves_down_one_pixel_at_a_time() {
    let tree = wrapped(
        130.0,
        "left",
        vec![declaration(P::WrapShape, shape(CIRCLE))],
        &words(6, "aaaaaaaaaaa"),
    );
    let first = lines(&tree)[0];
    assert!(
        (first.0 - 71.78).abs() < 0.02 && (first.1 - 95.0).abs() < 1e-6,
        "{:?}",
        lines(&tree)
    );
    let triangle = r#"{"kind":"clipShape","clips":[{"shape":{"polygon":{"points":[{"x":{"value":0,"unit":"px"},"y":{"value":0,"unit":"px"}},{"x":{"value":100,"unit":"percent"},"y":{"value":0,"unit":"px"}},{"x":{"value":0,"unit":"px"},"y":{"value":100,"unit":"percent"}}]}},"referenceBox":"marginBox"}]}"#;
    let tree = wrapped(
        130.0,
        "left",
        vec![declaration(P::WrapShape, shape(triangle))],
        &words(4, "aaaaaaaaaaa"),
    );
    let starts: Vec<(f64, f64)> = lines(&tree).iter().map(|line| (line.0, line.1)).collect();
    assert_eq!(
        starts,
        vec![(72.0, 28.0), (60.0, 40.0), (48.0, 52.0), (36.0, 64.0)]
    );
}

#[test]
fn a_path_uses_its_exact_outline_and_a_path_margin_stays_unresolved() {
    let path = r#"{"kind":"clipShape","clips":[{"shape":{"path":{"segments":[{"kind":"move","x":0,"y":0},{"kind":"quadratic","x1":100,"y1":50,"x":0,"y":100},{"kind":"close"}]}},"referenceBox":"marginBox"}]}"#;
    let tree = wrapped(
        200.0,
        "left",
        vec![declaration(P::WrapShape, shape(path))],
        &words(66, "aa"),
    );
    // Chrome rasterizes the curve and gives 21, 37, 46, 50, 50, 48: within 0.6px.
    assert_starts(&tree, &[21.12, 36.48, 46.08, 49.92, 50.0, 48.0], 0.02);
    let tree = wrapped(
        200.0,
        "left",
        vec![
            declaration(P::WrapShape, shape(path)),
            declaration(P::WrapShapeMargin, px(10.0)),
        ],
        &words(66, "aa"),
    );
    assert_starts(&tree, &[100.0, 100.0], 0.0);
    let float = box_by_id(&tree, "f");
    assert!(
        float
            .unresolved
            .iter()
            .any(|reason| reason.contains("path()") && reason.contains("margin box")),
        "{:?}",
        float.unresolved
    );
}

#[test]
fn an_image_shape_is_reported_and_the_lines_keep_the_margin_box() {
    let image = sm::StyleValue::Unresolved {
        text: "url(a.png)".into(),
        reason: "wrapShape from image or gradient alpha is not modeled".into(),
        refinement: None,
    };
    let tree = wrapped(
        200.0,
        "left",
        vec![declaration(P::WrapShape, image)],
        &words(30, "aa"),
    );
    assert_starts(&tree, &[100.0, 100.0], 0.0);
    assert!(
        box_by_id(&tree, "f")
            .unresolved
            .iter()
            .any(|reason| reason.contains("image")),
        "{:?}",
        box_by_id(&tree, "f").unresolved
    );
}

/// A polygon with `points` (px pairs) in the margin box.
fn polygon(points: &[(f64, f64)]) -> sm::StyleValue {
    let points: Vec<String> = points
        .iter()
        .map(|(x, y)| {
            format!(r#"{{"x":{{"value":{x},"unit":"px"}},"y":{{"value":{y},"unit":"px"}}}}"#)
        })
        .collect();
    shape(&format!(
        r#"{{"kind":"clipShape","clips":[{{"shape":{{"polygon":{{"points":[{}]}}}},"referenceBox":"marginBox"}}]}}"#,
        points.join(",")
    ))
}

#[test]
fn an_edge_that_only_touches_a_line_does_not_push_it_aside() {
    // Chrome 160, 20px lines beside a 100x100 left float: a line above, below or at a
    // step of a polygon only touches its edge there and keeps the room.
    type Case<'a> = (&'a [(f64, f64)], f64, [f64; 5]);
    let cases: [Case; 4] = [
        (
            &[(0.0, 20.0), (60.0, 20.0), (60.0, 80.0), (0.0, 80.0)],
            0.0,
            [0.0, 60.0, 60.0, 60.0, 0.0],
        ),
        (
            &[
                (0.0, 0.0),
                (60.0, 0.0),
                (60.0, 40.0),
                (30.0, 40.0),
                (30.0, 100.0),
                (0.0, 100.0),
            ],
            0.0,
            [60.0, 60.0, 30.0, 30.0, 30.0],
        ),
        (
            &[
                (0.0, 0.0),
                (30.0, 0.0),
                (30.0, 40.0),
                (60.0, 40.0),
                (60.0, 100.0),
                (0.0, 100.0),
            ],
            0.0,
            [30.0, 30.0, 60.0, 60.0, 60.0],
        ),
        (
            &[(0.0, 40.0), (60.0, 40.0), (60.0, 60.0), (0.0, 60.0)],
            20.0,
            [0.0, 80.0, 80.0, 80.0, 0.0],
        ),
    ];
    for (points, margin, expected) in cases {
        let mut style = vec![declaration(P::WrapShape, polygon(points))];
        if margin > 0.0 {
            style.push(declaration(P::WrapShapeMargin, px(margin)));
        }
        let tree = wrapped_at(20.0, 300.0, "left", style, &words(120, "aa"));
        assert_starts(&tree, &expected, 0.02);
    }
}

#[test]
fn an_empty_inset_still_grows_by_its_shape_margin() {
    // Chrome 160, 20px lines beside a 100x100 left float with `shape-margin: 20px`.
    let inset = |top: f64, right: f64, bottom: f64, left: f64| {
        shape(&format!(
            r#"{{"kind":"clipShape","clips":[{{"shape":{{"inset":{{"top":{{"value":{top},"unit":"percent"}},"right":{{"value":{right},"unit":"percent"}},"bottom":{{"value":{bottom},"unit":"percent"}},"left":{{"value":{left},"unit":"percent"}}}}}},"referenceBox":"marginBox"}}]}}"#
        ))
    };
    for (value, expected) in [
        (inset(0.0, 100.0, 0.0, 0.0), [20.0, 20.0, 20.0, 20.0, 20.0]),
        (
            inset(50.0, 50.0, 50.0, 50.0),
            [0.0, 67.32, 70.0, 67.32, 0.0],
        ),
        (inset(60.0, 60.0, 60.0, 60.0), [0.0, 0.0, 80.0, 80.0, 0.0]),
        (
            inset(0.0, 80.0, 0.0, 80.0),
            [100.0, 100.0, 100.0, 100.0, 100.0],
        ),
    ] {
        let style = vec![
            declaration(P::WrapShape, value),
            declaration(P::WrapShapeMargin, px(20.0)),
        ];
        let tree = wrapped_at(20.0, 300.0, "left", style, &words(120, "aa"));
        assert_starts(&tree, &expected, 0.05);
    }
    // Without a margin an empty inset pushes nothing aside.
    let tree = wrapped_at(
        20.0,
        300.0,
        "left",
        vec![declaration(P::WrapShape, inset(50.0, 50.0, 50.0, 50.0))],
        &words(120, "aa"),
    );
    assert_starts(&tree, &[0.0; 5], 0.0);
}
