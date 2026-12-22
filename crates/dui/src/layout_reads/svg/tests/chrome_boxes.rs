//! Rectangles of whole SVG documents, against values Chrome gave.

use super::*;

#[test]
fn svg_all_primitives_and_transforms_match_chrome() {
    // Matches live Chromium probe 1/2/3/4/5/8 values to 4 decimal places.
    let rect_rot = with_xpath(
        el(
            "r-rot",
            "rect",
            &[
                ("x", "10"),
                ("y", "20"),
                ("width", "30"),
                ("height", "40"),
                ("transform", "rotate(45 25 40)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/rect[1]",
    );
    let rect_skewx = with_xpath(
        el(
            "r-skewx",
            "rect",
            &[
                ("x", "10"),
                ("y", "20"),
                ("width", "30"),
                ("height", "40"),
                ("transform", "skewX(30)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/rect[2]",
    );
    let rect_skewy = with_xpath(
        el(
            "r-skewy",
            "rect",
            &[
                ("x", "10"),
                ("y", "20"),
                ("width", "30"),
                ("height", "40"),
                ("transform", "skewY(30)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/rect[3]",
    );
    let rect_matrix = with_xpath(
        el(
            "r-mat",
            "rect",
            &[
                ("x", "0"),
                ("y", "0"),
                ("width", "10"),
                ("height", "20"),
                ("transform", "matrix(1, 0.5, -0.5, 1, 10, 20)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/rect[4]",
    );
    let ellipse_auto = with_xpath(
        el(
            "ell-auto",
            "ellipse",
            &[("cx", "50"), ("cy", "50"), ("rx", "10")],
            Vec::new(),
        ),
        "/svg[1]/ellipse[1]",
    );
    let line = with_xpath(
        el(
            "ln",
            "line",
            &[("x1", "10"), ("y1", "20"), ("x2", "50"), ("y2", "60")],
            Vec::new(),
        ),
        "/svg[1]/line[1]",
    );
    let polyline = with_xpath(
        el(
            "pl",
            "polyline",
            &[("points", "0,0 10,20 30,5")],
            Vec::new(),
        ),
        "/svg[1]/polyline[1]",
    );
    let polygon = with_xpath(
        el(
            "pg",
            "polygon",
            &[("points", "5 5, 25 5, 15 35")],
            Vec::new(),
        ),
        "/svg[1]/polygon[1]",
    );
    let path_quad_rel = with_xpath(
        el(
            "pq",
            "path",
            &[("d", "M0 0 Q50 100 100 0 t100 0 h-20 v10 z")],
            Vec::new(),
        ),
        "/svg[1]/path[1]",
    );
    let path_arc_large = with_xpath(
        el(
            "pa",
            "path",
            &[("d", "M50 50 A30 20 45 1 0 80 60")],
            Vec::new(),
        ),
        "/svg[1]/path[2]",
    );
    let circle_rot = with_xpath(
        el(
            "c-rot",
            "circle",
            &[
                ("cx", "50"),
                ("cy", "50"),
                ("r", "10"),
                ("transform", "rotate(45 50 50)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/circle[1]",
    );
    let svg = el(
        "svg",
        "svg",
        &[
            ("width", "200"),
            ("height", "200"),
            ("viewBox", "0 0 200 200"),
        ],
        vec![
            sm::Node::Element(rect_rot),
            sm::Node::Element(rect_skewx),
            sm::Node::Element(rect_skewy),
            sm::Node::Element(rect_matrix),
            sm::Node::Element(ellipse_auto),
            sm::Node::Element(line),
            sm::Node::Element(polyline),
            sm::Node::Element(polygon),
            sm::Node::Element(path_quad_rel),
            sm::Node::Element(path_arc_large),
            sm::Node::Element(circle_rot),
        ],
    );
    let vis = visual_matrix(
        20.0,
        30.0,
        200.0,
        200.0,
        VisualMatrix {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 20.0,
            f: 30.0,
        },
    );
    let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (200.0, 200.0), Some(vis));
    assert!(unresolved.is_empty(), "{unresolved:?}");
    assert_rect_close(
        &boxes["/svg[1]/rect[1]"],
        (20.2513, 45.2513, 49.4975, 49.4975),
        "rect_rot",
    );
    assert_rect_close(
        &boxes["/svg[1]/rect[2]"],
        (41.5470, 50.0, 53.0940, 40.0),
        "rect_skewx",
    );
    assert_rect_close(
        &boxes["/svg[1]/rect[3]"],
        (30.0, 55.7735, 30.0, 57.3205),
        "rect_skewy",
    );
    assert_rect_close(
        &boxes["/svg[1]/rect[4]"],
        (20.0, 50.0, 20.0, 25.0),
        "rect_matrix",
    );
    assert_rect_close(
        &boxes["/svg[1]/ellipse[1]"],
        (60.0, 70.0, 20.0, 20.0),
        "ellipse_auto",
    );
    assert_rect_close(&boxes["/svg[1]/line[1]"], (30.0, 50.0, 40.0, 40.0), "line");
    assert_rect_close(
        &boxes["/svg[1]/polyline[1]"],
        (20.0, 30.0, 30.0, 20.0),
        "polyline",
    );
    assert_rect_close(
        &boxes["/svg[1]/polygon[1]"],
        (25.0, 35.0, 20.0, 30.0),
        "polygon",
    );
    assert_rect_close(
        &boxes["/svg[1]/path[1]"],
        (20.0, -20.0, 200.0, 100.0),
        "path_quad_rel",
    );
    assert_rect_close(
        &boxes["/svg[1]/path[2]"],
        (60.6475, 80.0, 50.9902, 49.9195),
        "path_arc_large",
    );
    assert_rect_close(
        &boxes["/svg[1]/circle[1]"],
        (55.8579, 65.8579, 28.2843, 28.2843),
        "circle_rot",
    );
}

#[test]
fn svg_nested_rotations_compose_ctm_before_transforming_bbox() {
    // Matches Chrome probe 3: rotating a group (30deg) and its rect child (45deg)
    // must compose into rotate(75deg) for the rect instead of double-AABB-inflating.
    let inner = with_xpath(
        el(
            "r",
            "rect",
            &[
                ("x", "0"),
                ("y", "0"),
                ("width", "20"),
                ("height", "10"),
                ("transform", "rotate(45)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/g[1]/rect[1]",
    );
    let group = with_xpath(
        el(
            "g",
            "g",
            &[("transform", "rotate(30)")],
            vec![sm::Node::Element(inner)],
        ),
        "/svg[1]/g[1]",
    );
    let svg = el(
        "svg",
        "svg",
        &[
            ("width", "200"),
            ("height", "200"),
            ("viewBox", "0 0 200 200"),
        ],
        vec![sm::Node::Element(group)],
    );
    let vis = visual_matrix(
        20.0,
        30.0,
        200.0,
        200.0,
        VisualMatrix {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 20.0,
            f: 30.0,
        },
    );
    let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (200.0, 200.0), Some(vis));
    assert!(unresolved.is_empty(), "{unresolved:?}");
    assert_rect_close(
        &boxes["/svg[1]/g[1]/rect[1]"],
        (10.3407, 30.0, 14.8356, 21.9067),
        "rect_composed_rot",
    );
    assert_rect_close(
        &boxes["/svg[1]/g[1]"],
        (3.2697, 26.4645, 28.9778, 28.9778),
        "group_rot",
    );
}

#[test]
fn svg_nested_viewports_and_percentages_match_chrome() {
    // Matches Chrome probe 4: nested <svg> with x/y/width/height/viewBox/transform
    // and percentage lengths resolved against the nearest SVG viewport.
    let nested_rect = with_xpath(
        el(
            "nr",
            "rect",
            &[("x", "5"), ("y", "5"), ("width", "10"), ("height", "10")],
            Vec::new(),
        ),
        "/svg[1]/svg[1]/rect[1]",
    );
    let nested_svg = with_xpath(
        el(
            "nsvg",
            "svg",
            &[
                ("x", "10"),
                ("y", "20"),
                ("width", "100"),
                ("height", "80"),
                ("viewBox", "0 0 50 40"),
                ("transform", "rotate(30)"),
            ],
            vec![sm::Node::Element(nested_rect)],
        ),
        "/svg[1]/svg[1]",
    );
    let pct_circle = with_xpath(
        el(
            "pc",
            "circle",
            &[("cx", "20%"), ("cy", "40%"), ("r", "10%")],
            Vec::new(),
        ),
        "/svg[1]/circle[1]",
    );
    let nested_pct_rect = with_xpath(
        el(
            "npr",
            "rect",
            &[
                ("x", "10%"),
                ("y", "20%"),
                ("width", "50%"),
                ("height", "50%"),
            ],
            Vec::new(),
        ),
        "/svg[1]/svg[2]/rect[1]",
    );
    let nested_pct_svg = with_xpath(
        el(
            "npsvg",
            "svg",
            &[
                ("x", "10%"),
                ("y", "20%"),
                ("width", "50%"),
                ("height", "50%"),
            ],
            vec![sm::Node::Element(nested_pct_rect)],
        ),
        "/svg[1]/svg[2]",
    );
    let svg = el(
        "svg",
        "svg",
        &[
            ("width", "200"),
            ("height", "100"),
            ("viewBox", "0 0 100 50"),
        ],
        vec![
            sm::Node::Element(nested_svg),
            sm::Node::Element(pct_circle),
            sm::Node::Element(nested_pct_svg),
        ],
    );
    let vis = visual_matrix(
        300.0,
        0.0,
        200.0,
        100.0,
        VisualMatrix {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 300.0,
            f: 0.0,
        },
    );
    let (boxes, unresolved) = run_svg_fixture(svg, (300.0, 0.0), (200.0, 100.0), Some(vis));
    assert!(unresolved.is_empty(), "{unresolved:?}");
    assert_rect_close(
        &boxes["/svg[1]/circle[1]"],
        (324.1886, 24.1886, 31.6228, 31.6228),
        "pct_circle",
    );
    assert_rect_close(
        &boxes["/svg[1]/svg[2]/rect[1]"],
        (330.0, 30.0, 50.0, 25.0),
        "nested_pct_rect",
    );
    assert_rect_close(
        &boxes["/svg[1]/svg[2]"],
        (330.0, 30.0, 50.0, 25.0),
        "nested_pct_svg",
    );
    // Nested rotated svg inside 2x outer viewport:
    // local (5,5,10,10) -> rotate(30)*T(10,20)*scale(2,2) -> (-7.6795, 35.9808, 27.3205, 27.3205)
    // -> outer scale(2,2) + T(300,0) -> (284.6410, 71.9615, 54.6410, 54.6410)
    assert_rect_close(
        &boxes["/svg[1]/svg[1]/rect[1]"],
        (284.6410, 71.9615, 54.6410, 54.6410),
        "nested_rot_rect",
    );
    assert_rect_close(
        &boxes["/svg[1]/svg[1]"],
        (284.6410, 71.9615, 54.6410, 54.6410),
        "nested_rot_svg",
    );
}

#[test]
fn svg_border_padding_zoom_anchor_and_css_transform_override() {
    // Outer <svg> with border + padding + zoom=2 (no viewBox), an <a> container,
    // and CSS transform: none overriding an SVG transform attribute.
    let mut css_none_rect = with_xpath(
        el(
            "r-none",
            "rect",
            &[
                ("x", "5"),
                ("y", "10"),
                ("width", "10"),
                ("height", "20"),
                ("transform", "translate(100 100)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/a[1]/rect[1]",
    );
    css_none_rect.style.push(sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::Transform,
        value: sm::StyleValue::Keyword {
            value: "none".to_owned(),
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: "transform: none".to_owned(),
            location: loc(),
        },
    });
    let anchor = with_xpath(
        el("a", "a", &[], vec![sm::Node::Element(css_none_rect)]),
        "/svg[1]/a[1]",
    );
    let mut svg = el(
        "svg",
        "svg",
        &[("width", "100"), ("height", "100")],
        vec![sm::Node::Element(anchor)],
    );
    svg.props
        .insert("data-dui-execution-xpath".to_owned(), lit("/svg[1]"));
    let root = sm::Node::Element(el("root", "div", &[], vec![sm::Node::Element(svg)]));
    let mut svg_box = box_node("svg", "svg", 10.0, 20.0, 212.0, 212.0, Vec::new());
    svg_box.border.top = 2.0;
    svg_box.border.right = 2.0;
    svg_box.border.bottom = 2.0;
    svg_box.border.left = 2.0;
    svg_box.padding.top = 4.0;
    svg_box.padding.right = 4.0;
    svg_box.padding.bottom = 4.0;
    svg_box.padding.left = 4.0;
    let tree = BoxTree {
        component: "root".to_owned(),
        viewport: Size2 {
            width: 400.0,
            height: 400.0,
        },
        root: box_node("root", "div", 0.0, 0.0, 400.0, 400.0, vec![svg_box]),
    };
    let mut svg_fact = fact("inline-block");
    svg_fact.effective_zoom = Some(2.0);
    let facts = LayoutFacts::from([
        ("root".to_owned(), fact("block")),
        ("svg".to_owned(), svg_fact),
    ]);
    let visuals = BTreeMap::from([(
        "svg".to_owned(),
        Some(visual_matrix(
            10.0,
            20.0,
            212.0,
            212.0,
            VisualMatrix {
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 1.0,
                e: 10.0,
                f: 20.0,
            },
        )),
    )]);
    let (boxes, unresolved) = measurement_boxes(
        measurement_elements_with_report(&root, None, None, None),
        &tree,
        &facts,
        &visuals,
        true,
        None,
        &Default::default(),
    );
    assert!(unresolved.is_empty(), "{unresolved:?}");
    // Content origin = (10 + 2 + 4, 20 + 2 + 4) = (16, 26); zoom = 2 ->
    // rect (5, 10, 10, 20) maps to (16 + 10, 26 + 20, 20, 40) = (26, 46, 20, 40).
    for key in ["/svg[1]/a[1]", "/svg[1]/a[1]/rect[1]"] {
        assert_rect_close(&boxes[key], (26.0, 46.0, 20.0, 40.0), key);
    }
}
