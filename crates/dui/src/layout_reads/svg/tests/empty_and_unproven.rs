//! Elements that answer an empty rectangle or none at all.

use super::*;

#[test]
fn svg_zero_sized_shapes_and_display_none_do_not_render_or_expand_groups() {
    // Matches Chrome probes 2 & 4: zero width/height/radius shapes transform (0,0,0,0)
    // through their CTM and do not contribute to parent <g> unions; display:none children
    // answer (0,0,0,0) and do not contribute to parent <g>.
    let rect_w0 = with_xpath(
        el(
            "r0",
            "rect",
            &[
                ("x", "10"),
                ("y", "20"),
                ("width", "0"),
                ("height", "30"),
                ("transform", "rotate(45 50 50)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/g[1]/rect[1]",
    );
    let circle_r0 = with_xpath(
        el(
            "c0",
            "circle",
            &[("cx", "50"), ("cy", "50"), ("r", "0")],
            Vec::new(),
        ),
        "/svg[1]/g[1]/circle[1]",
    );
    let mut hidden_rect = with_xpath(
        el(
            "rh",
            "rect",
            &[("x", "0"), ("y", "0"), ("width", "99"), ("height", "99")],
            Vec::new(),
        ),
        "/svg[1]/g[1]/rect[2]",
    );
    hidden_rect.style.push(sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::Display,
        value: sm::StyleValue::Keyword {
            value: "none".to_owned(),
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text: "display:none;".to_owned(),
            location: loc(),
        },
    });
    let visible_rect = with_xpath(
        el(
            "rv",
            "rect",
            &[("x", "50"), ("y", "50"), ("width", "10"), ("height", "10")],
            Vec::new(),
        ),
        "/svg[1]/g[1]/rect[3]",
    );
    let group = with_xpath(
        el(
            "g",
            "g",
            &[],
            vec![
                sm::Node::Element(rect_w0),
                sm::Node::Element(circle_r0),
                sm::Node::Element(hidden_rect),
                sm::Node::Element(visible_rect),
            ],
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
        (70.0, 9.2893, 0.0, 0.0),
        "rect_w0_rot",
    );
    assert_rect_close(
        &boxes["/svg[1]/g[1]/circle[1]"],
        (20.0, 30.0, 0.0, 0.0),
        "circle_r0",
    );
    assert_eq!(
        boxes["/svg[1]/g[1]/rect[2]"].get("hidden"),
        Some(&Value::Bool(true))
    );
    assert_rect_close(
        &boxes["/svg[1]/g[1]/rect[2]"],
        (0.0, 0.0, 0.0, 0.0),
        "hidden_rect",
    );
    assert_rect_close(
        &boxes["/svg[1]/g[1]"],
        (70.0, 80.0, 10.0, 10.0),
        "group_union",
    );
}

#[test]
fn svg_never_rendered_elements_and_descendants_return_empty_zero_rect() {
    let defs_child = with_xpath(
        el(
            "dr",
            "rect",
            &[("width", "20"), ("height", "20")],
            Vec::new(),
        ),
        "/svg[1]/defs[1]/rect[1]",
    );
    let marker_child = with_xpath(
        el("mp", "path", &[("d", "M0 0 L10 5 L0 10 Z")], Vec::new()),
        "/svg[1]/marker[1]/path[1]",
    );
    let pattern_child = with_xpath(
        el(
            "pr",
            "rect",
            &[("width", "10"), ("height", "10")],
            Vec::new(),
        ),
        "/svg[1]/pattern[1]/rect[1]",
    );
    let filter_child = with_xpath(
        el(
            "fgb",
            "feGaussianBlur",
            &[("stdDeviation", "3")],
            Vec::new(),
        ),
        "/svg[1]/filter[1]/feGaussianBlur[1]",
    );
    let title = with_xpath(el("t", "title", &[], Vec::new()), "/svg[1]/title[1]");
    let defs = with_xpath(
        el("d", "defs", &[], vec![sm::Node::Element(defs_child)]),
        "/svg[1]/defs[1]",
    );
    let marker = with_xpath(
        el("m", "marker", &[], vec![sm::Node::Element(marker_child)]),
        "/svg[1]/marker[1]",
    );
    let pattern = with_xpath(
        el(
            "pat",
            "pattern",
            &[],
            vec![sm::Node::Element(pattern_child)],
        ),
        "/svg[1]/pattern[1]",
    );
    let filter = with_xpath(
        el("flt", "filter", &[], vec![sm::Node::Element(filter_child)]),
        "/svg[1]/filter[1]",
    );
    let svg = el(
        "svg",
        "svg",
        &[
            ("width", "100"),
            ("height", "100"),
            ("viewBox", "0 0 100 100"),
        ],
        vec![
            sm::Node::Element(title),
            sm::Node::Element(defs),
            sm::Node::Element(marker),
            sm::Node::Element(pattern),
            sm::Node::Element(filter),
        ],
    );
    let vis = visual_matrix(
        20.0,
        30.0,
        100.0,
        100.0,
        VisualMatrix {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 20.0,
            f: 30.0,
        },
    );
    let (boxes, unresolved) = run_svg_fixture(svg, (20.0, 30.0), (100.0, 100.0), Some(vis));
    assert!(unresolved.is_empty(), "{unresolved:?}");
    for key in [
        "/svg[1]/title[1]",
        "/svg[1]/defs[1]",
        "/svg[1]/defs[1]/rect[1]",
        "/svg[1]/marker[1]",
        "/svg[1]/marker[1]/path[1]",
        "/svg[1]/pattern[1]",
        "/svg[1]/pattern[1]/rect[1]",
        "/svg[1]/filter[1]",
        "/svg[1]/filter[1]/feGaussianBlur[1]",
    ] {
        let entry = boxes.get(key).expect(key);
        assert_eq!(entry.get("hidden"), Some(&Value::Bool(true)), "{key}");
        assert_rect_close(entry, (0.0, 0.0, 0.0, 0.0), key);
    }
}

#[test]
fn svg_unproven_elements_and_invalid_inputs_stay_unknown_with_reasons() {
    let text = with_xpath(
        el("txt", "text", &[("x", "10"), ("y", "20")], Vec::new()),
        "/svg[1]/text[1]",
    );
    let tspan = with_xpath(
        el("tsp", "tspan", &[], Vec::new()),
        "/svg[1]/text[1]/tspan[1]",
    );
    let mut text_with_span = text;
    text_with_span.children.push(sm::Node::Element(tspan));
    let use_el = with_xpath(
        el("u", "use", &[("href", "#a")], Vec::new()),
        "/svg[1]/use[1]",
    );
    let fo_div = with_xpath(
        el("fod", "div", &[], Vec::new()),
        "/svg[1]/foreignObject[1]/div[1]",
    );
    let foreign = with_xpath(
        el(
            "fo",
            "foreignObject",
            &[("width", "50"), ("height", "50")],
            vec![sm::Node::Element(fo_div)],
        ),
        "/svg[1]/foreignObject[1]",
    );
    let bad_path = with_xpath(
        el("bp", "path", &[("d", "L10 10")], Vec::new()),
        "/svg[1]/path[1]",
    );
    let mut css_transform_rect = with_xpath(
        el(
            "ctr",
            "rect",
            &[("width", "10"), ("height", "10")],
            Vec::new(),
        ),
        "/svg[1]/rect[1]",
    );
    css_transform_rect.style.push(sm::StyleDeclaration {
        important: None,
        property: sm::StyleProperty::Transform,
        value: sm::StyleValue::Unresolved {
            text: "rotate3d(1,1,1,45deg)".to_owned(),
            reason: "3d transform".to_owned(),
            refinement: None,
        },
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: "transform: rotate3d(1,1,1,45deg)".to_owned(),
            location: loc(),
        },
    });
    let mut indep_transform_rect = with_xpath(
        el(
            "itr",
            "rect",
            &[
                ("width", "10"),
                ("height", "10"),
                ("transform", "translate(5 5)"),
            ],
            Vec::new(),
        ),
        "/svg[1]/rect[2]",
    );
    indep_transform_rect
        .unmodeled_style
        .push(sm::UnmodeledStyle {
            substituted_value: None,
            css_property: "translate".to_owned(),
            syntax: sm::StyleSyntax::Inline,
            text: "translate: 10px 20px;".to_owned(),
            affects_paint: true,
            affects_layout: false,
            location: loc(),
        });
    let svg = el(
        "svg",
        "svg",
        &[
            ("width", "100"),
            ("height", "100"),
            ("viewBox", "0 0 100 100"),
        ],
        vec![
            sm::Node::Element(text_with_span),
            sm::Node::Element(use_el),
            sm::Node::Element(foreign),
            sm::Node::Element(bad_path),
            sm::Node::Element(css_transform_rect),
            sm::Node::Element(indep_transform_rect),
        ],
    );
    let vis = visual_matrix(
        0.0,
        0.0,
        100.0,
        100.0,
        VisualMatrix {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        },
    );
    let (boxes, unresolved) = run_svg_fixture(svg, (0.0, 0.0), (100.0, 100.0), Some(vis));
    for expected_unknown in [
        "/svg[1]/text[1]",
        "/svg[1]/text[1]/tspan[1]",
        "/svg[1]/use[1]",
        "/svg[1]/foreignObject[1]",
        "/svg[1]/foreignObject[1]/div[1]",
        "/svg[1]/path[1]",
        "/svg[1]/rect[1]",
        "/svg[1]/rect[2]",
    ] {
        assert!(
            !boxes.contains_key(expected_unknown),
            "{expected_unknown} should be unknown"
        );
        let row = unresolved
            .iter()
            .find(|row| row.get("xpath").and_then(Value::as_str) == Some(expected_unknown))
            .unwrap_or_else(|| panic!("missing unresolved row for {expected_unknown}"));
        let reasons = row
            .get("reasons")
            .and_then(Value::as_array)
            .expect("reasons");
        assert!(!reasons.is_empty(), "{expected_unknown}");
    }

    // Unproven outer <svg> visual transform keeps SVG descendants unknown.
    let rect = with_xpath(
        el(
            "r",
            "rect",
            &[("width", "10"), ("height", "10")],
            Vec::new(),
        ),
        "/svg[1]/rect[1]",
    );
    let svg = el(
        "svg",
        "svg",
        &[
            ("width", "100"),
            ("height", "100"),
            ("viewBox", "0 0 100 100"),
        ],
        vec![sm::Node::Element(rect)],
    );
    let (boxes, unresolved) = run_svg_fixture(svg, (0.0, 0.0), (100.0, 100.0), None);
    assert!(!boxes.contains_key("/svg[1]/rect[1]"));
    assert!(
        unresolved
            .iter()
            .any(|row| row.get("xpath").and_then(Value::as_str) == Some("/svg[1]/rect[1]")),
        "{unresolved:?}"
    );
}
