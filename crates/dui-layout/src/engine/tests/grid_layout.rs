//! Grid tracks, areas and automatic placement.

use super::*;

#[test]
fn bare_grid_fractions_preserve_intrinsic_minima_on_both_axes() {
    use sm::StyleProperty as P;
    let fraction = sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 });
    let explicit = |min| {
        sm::GridTrack::MinMax(sm::MinMaxTrack {
            min: Box::new(min),
            max: Box::new(fraction.clone()),
        })
    };
    let zero = sm::GridTrack::Length(
        sm::Length {
            value: 0.,
            unit: sm::LengthUnit::Px,
        }
        .into(),
    );
    for (axis, size) in [
        (P::GridTemplateColumns, P::Width),
        (P::GridTemplateRows, P::Height),
    ] {
        let coordinate = |track| {
            let mut first = element("first", "div", vec![]);
            first.style.push(declaration(size, px(80.)));
            let mut second = element("second", "div", vec![]);
            second.style.push(declaration(size, px(60.)));
            let mut grid = element(
                "root",
                "div",
                vec![sm::Node::Element(first), sm::Node::Element(second)],
            );
            grid.style.extend([
                declaration(P::Display, keyword("grid")),
                declaration(size, px(100.)),
                declaration(
                    axis,
                    sm::StyleValue::Tracks {
                        tracks: vec![track, sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto)],
                    },
                ),
            ]);
            let tree = layout_test_tree(grid);
            let second = box_by_id(&tree, "second");
            if size == P::Width { second.x } else { second.y }
        };
        assert_eq!(coordinate(fraction.clone()), 80.);
        assert_eq!(
            coordinate(explicit(sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto))),
            80.
        );
        assert_eq!(coordinate(explicit(zero.clone())), 40.);
    }
}

#[test]
fn a_grid_container_exports_its_gaps() {
    use sm::StyleProperty as P;
    let cells = (0..4)
        .map(|index| {
            let mut cell = element(&format!("cell-{index}"), "div", Vec::new());
            cell.style.push(declaration(P::Height, px(20.0)));
            sm::Node::Element(cell)
        })
        .collect();
    let mut grid = displayed(element("grid", "div", cells), "grid");
    grid.style.extend([
        declaration(P::Width, px(200.0)),
        declaration(P::GridTemplateColumns, fixed_grid_tracks(&[60.0, 60.0])),
        declaration(P::ColumnGap, px(10.0)),
        declaration(P::RowGap, px(6.0)),
    ]);
    let input = LayoutInput {
        component: "component".to_owned(),
        width: 500.0,
        height: 500.0,
        root_font_size: Some(16.0),
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let tree = layout_model(
        &test_model(grid),
        &input,
        &mut DeterministicTextMeasurer::default(),
    )
    .expect("grid layout");
    let grid = box_by_id(&tree, "grid");
    let column = crate::GapSegment {
        axis: crate::GapAxis::Column,
        x: grid.x + 60.0,
        y: grid.y,
        width: 10.0,
        height: 46.0,
        cells: grid.gaps[0].cells.clone(),
    };
    let row = crate::GapSegment {
        axis: crate::GapAxis::Row,
        x: grid.x,
        y: grid.y + 20.0,
        width: 130.0,
        height: 6.0,
        cells: grid.gaps[1].cells.clone(),
    };
    assert_eq!(grid.gaps, vec![column, row], "{grid:?}");
    // The column gap crosses both rows and the row gap both columns.
    let along = |gap: &crate::GapSegment| -> Vec<(f64, f64)> {
        gap.cells
            .iter()
            .map(|cell| (cell.start, cell.end))
            .collect()
    };
    assert_eq!(along(&grid.gaps[0]), [(0.0, 20.0), (26.0, 46.0)]);
    assert_eq!(along(&grid.gaps[1]), [(0.0, 60.0), (70.0, 130.0)]);
    // Every cell has an item on both sides and none spans a gap.
    assert!(
        grid.gaps
            .iter()
            .flat_map(|gap| &gap.cells)
            .all(|cell| cell.before && cell.after && !cell.spanned)
    );
    // A block box has no gaps.
    assert!(box_by_id(&tree, "cell-0").gaps.is_empty());
}

fn test_grid(items: &[&str]) -> sm::Element {
    let mut grid = element(
        "grid",
        "div",
        items
            .iter()
            .map(|id| sm::Node::Element(element(id, "div", Vec::new())))
            .collect(),
    );
    grid.style.extend([
        declaration(sm::StyleProperty::Display, keyword("grid")),
        declaration(sm::StyleProperty::Width, px(300.0)),
    ]);
    grid
}

#[test]
fn content_stretch_distributes_grid_space_but_keeps_flex_main_start() {
    use sm::StyleProperty as P;
    let mut grid = test_grid(&["a", "b"]);
    grid.style.extend([
        declaration(P::GridAutoFlow, keyword("column")),
        declaration(P::JustifyContent, keyword("stretch")),
    ]);
    let tree = layout_test_tree(grid);
    assert_eq!(box_by_id(&tree, "a").width, 150.0);
    assert_eq!(box_by_id(&tree, "b").x, 150.0);
    for (direction, x, y) in [
        ("row", 0., 0.),
        ("row-reverse", 160., 0.),
        ("column", 0., 0.),
        ("column-reverse", 0., 80.),
    ] {
        let mut child = element("item", "div", vec![]);
        child.style.extend([
            declaration(P::Width, px(40.)),
            declaration(P::Height, px(20.)),
        ]);
        let mut parent = element("parent", "div", vec![sm::Node::Element(child)]);
        parent.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword(direction)),
            declaration(P::Width, px(200.)),
            declaration(P::Height, px(100.)),
            declaration(P::JustifyContent, keyword("stretch")),
        ]);
        let tree = layout_test_tree(parent);
        let item = box_by_id(&tree, "item");
        assert_eq!(
            (item.x, item.y, item.width, item.height),
            (x, y, 40., 20.),
            "{direction}"
        );

        let mut text = sized_text_root("text", "aa", 100.);
        text.style.extend([
            declaration(P::Display, keyword("inline-flex")),
            declaration(P::Direction, keyword(direction)),
            declaration(P::Height, px(40.)),
            declaration(P::LineHeight, px(20.)),
            declaration(P::JustifyContent, keyword("stretch")),
        ]);
        let tree = layout_test_tree(text);
        let line = &box_by_id(&tree, "text").text_lines[0];
        let left = if direction == "row-reverse" { 89.6 } else { 0. };
        let top = if direction == "column-reverse" {
            20.
        } else {
            0.
        };
        assert!(
            (line.x - left).abs() < 0.01 && (line.y - top).abs() < 0.01,
            "{direction} {line:?}"
        );
    }
}

#[test]
fn grid_auto_flow_alone_switches_from_one_full_column_to_two_auto_columns() {
    let mut grid = test_grid(&["a", "b"]);
    let original = layout_test_tree(grid.clone());
    assert_eq!(box_by_id(&original, "a").width, 300.0);
    assert_eq!(box_by_id(&original, "b").x, 0.0);

    grid.style.push(declaration(
        sm::StyleProperty::GridAutoFlow,
        keyword("column"),
    ));
    let columns = layout_test_tree(grid);
    assert_eq!(box_by_id(&columns, "a").width, 150.0);
    assert_eq!(box_by_id(&columns, "b").x, 150.0);
}

#[test]
fn grid_auto_column_flow_starts_with_the_first_implicit_track() {
    let mut grid = test_grid(&["a", "b", "c"]);
    grid.style.extend([
        declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
        declaration(
            sm::StyleProperty::GridAutoColumns,
            fixed_grid_tracks(&[24.0, 40.0]),
        ),
        declaration(sm::StyleProperty::ColumnGap, px(6.0)),
    ]);
    let tree = layout_test_tree(grid);
    for (id, x, width) in [("a", 0.0, 24.0), ("b", 30.0, 40.0), ("c", 76.0, 24.0)] {
        let item = box_by_id(&tree, id);
        assert_eq!((item.x, item.y, item.width), (x, 0.0, width), "{id}");
    }
}

#[test]
fn grid_auto_column_flow_wraps_at_explicit_rows_and_keeps_explicit_columns() {
    let mut grid = test_grid(&["a", "b", "c", "d", "e"]);
    grid.style.extend([
        declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
        declaration(
            sm::StyleProperty::GridTemplateRows,
            fixed_grid_tracks(&[10.0, 20.0]),
        ),
        declaration(
            sm::StyleProperty::GridTemplateColumns,
            fixed_grid_tracks(&[15.0]),
        ),
        declaration(
            sm::StyleProperty::GridAutoColumns,
            fixed_grid_tracks(&[24.0, 40.0]),
        ),
    ]);
    let tree = layout_test_tree(grid);
    for (id, x, y, width) in [
        ("a", 0.0, 0.0, 15.0),
        ("b", 0.0, 10.0, 15.0),
        ("c", 15.0, 0.0, 24.0),
        ("e", 39.0, 0.0, 40.0),
    ] {
        let item = box_by_id(&tree, id);
        assert_eq!((item.x, item.y, item.width), (x, y, width), "{id}");
    }
}

#[test]
fn grid_auto_row_flow_respects_spans_and_cycles_implicit_rows() {
    let mut grid = test_grid(&["wide", "a", "b", "c"]);
    let sm::Node::Element(wide) = &mut grid.children[0] else {
        panic!("expected grid item")
    };
    wide.style.push(declaration(
        sm::StyleProperty::GridColumnSpan,
        sm::StyleValue::Number { value: 2.0 },
    ));
    grid.style.extend([
        declaration(sm::StyleProperty::GridAutoFlow, keyword("row")),
        declaration(
            sm::StyleProperty::GridTemplateColumns,
            fixed_grid_tracks(&[50.0, 70.0]),
        ),
        declaration(
            sm::StyleProperty::GridAutoRows,
            fixed_grid_tracks(&[18.0, 30.0]),
        ),
        declaration(sm::StyleProperty::Gap, px(4.0)),
    ]);
    let tree = layout_test_tree(grid);
    let wide = box_by_id(&tree, "wide");
    assert_eq!((wide.width, wide.height), (124.0, 18.0));
    let b = box_by_id(&tree, "b");
    assert_eq!((b.x, b.y, b.height), (54.0, 22.0, 30.0));
    let c = box_by_id(&tree, "c");
    assert_eq!((c.x, c.y, c.height), (0.0, 56.0, 18.0));
}

#[test]
fn grid_auto_intrinsic_columns_use_content_width_before_the_next_item() {
    let mut grid = test_grid(&["a", "b"]);
    let sm::Node::Element(first) = &mut grid.children[0] else {
        panic!("expected grid item")
    };
    first
        .style
        .push(declaration(sm::StyleProperty::Width, px(48.0)));
    grid.style.extend([
        declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
        declaration(
            sm::StyleProperty::GridAutoColumns,
            sm::StyleValue::Tracks {
                tracks: vec![sm::GridTrack::Keyword(sm::GridTrackKeyword::MaxContent)],
            },
        ),
        declaration(sm::StyleProperty::Gap, px(10.0)),
    ]);
    let tree = layout_test_tree(grid);
    assert_eq!(box_by_id(&tree, "b").x, 58.0);
}

#[test]
fn grid_auto_unknown_winners_keep_evidence_without_reusing_overridden_values() {
    let mut grid = test_grid(&["a", "b"]);
    grid.style.extend([
        declaration(sm::StyleProperty::GridAutoFlow, keyword("column")),
        declaration(
            sm::StyleProperty::GridAutoFlow,
            sm::StyleValue::Unresolved {
                text: "dense".to_owned(),
                reason: "unsupported flow".to_owned(),
                refinement: None,
            },
        ),
        declaration(
            sm::StyleProperty::GridAutoColumns,
            sm::StyleValue::Tracks {
                tracks: vec![sm::GridTrack::Length(
                    sm::Length {
                        value: 3.0,
                        unit: sm::LengthUnit::Ex,
                    }
                    .into(),
                )],
            },
        ),
        declaration(sm::StyleProperty::GridAutoRows, fixed_grid_tracks(&[18.0])),
    ]);
    let tree = layout_test_tree(grid);
    let grid = box_by_id(&tree, "grid");
    assert!(
        grid.unresolved
            .iter()
            .any(|s| s == "gridAutoFlow: unsupported flow")
    );
    assert!(
        grid.unresolved
            .iter()
            .any(|s| s == "gridAutoColumns: font metric font-relative is unknown")
    );
    assert_eq!(box_by_id(&tree, "b").y, 18.0);
}

#[test]
fn grid_span_two_places_wide_and_narrow_items_in_three_tracks() {
    let mut wide = element("wide", "div", Vec::new());
    wide.style.extend([
        declaration(sm::StyleProperty::GridColumnStart, keyword("span 2")),
        declaration(sm::StyleProperty::GridColumnEnd, keyword("span 2")),
        declaration(
            sm::StyleProperty::GridColumnSpan,
            sm::StyleValue::Number { value: 2.0 },
        ),
    ]);
    let narrow = element("narrow", "div", Vec::new());
    let track = || {
        sm::GridTrack::MinMax(sm::MinMaxTrack {
            min: Box::new(sm::GridTrack::Length(
                sm::Length {
                    value: 0.0,
                    unit: sm::LengthUnit::Px,
                }
                .into(),
            )),
            max: Box::new(sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 })),
        })
    };
    let mut grid = element(
        "grid",
        "div",
        vec![sm::Node::Element(wide), sm::Node::Element(narrow)],
    );
    grid.style.extend([
        declaration(sm::StyleProperty::Display, keyword("grid")),
        declaration(sm::StyleProperty::Width, px(632.0)),
        declaration(
            sm::StyleProperty::GridTemplateColumns,
            sm::StyleValue::Tracks {
                tracks: vec![track(), track(), track()],
            },
        ),
        declaration(sm::StyleProperty::Gap, px(16.0)),
    ]);
    let tree = layout_test_tree(grid);
    let wide_box = box_by_id(&tree, "wide");
    let narrow_box = box_by_id(&tree, "narrow");
    assert!((wide_box.width - 416.0).abs() < 0.01, "{wide_box:?}");
    assert!((narrow_box.width - 200.0).abs() < 0.01, "{narrow_box:?}");
    assert!((narrow_box.x - 432.0).abs() < 0.01, "{narrow_box:?}");
}

#[test]
fn grid_template_areas_places_coreui_scrollbar_in_auto_second_column() {
    fn named_area(name: &str) -> Vec<sm::StyleDeclaration> {
        let line = || sm::StyleValue::GridLine {
            name: name.to_owned(),
            index: None,
            span: false,
        };
        vec![
            declaration(sm::StyleProperty::GridRowStart, line()),
            declaration(sm::StyleProperty::GridColumnStart, line()),
            declaration(sm::StyleProperty::GridRowEnd, line()),
            declaration(sm::StyleProperty::GridColumnEnd, line()),
        ]
    }

    // Exact CoreUI scrollbar container pattern:
    // grid-template: ". scrollbar-y" 1fr "scrollbar-x ." auto / 1fr auto;
    for (viewport_w, viewport_h) in [(1440.0, 920.0), (390.0, 844.0)] {
        let viewport = element("viewport", "div", Vec::new());
        let mut scrollbar_y = element("scrollbar-y", "div", Vec::new());
        scrollbar_y.style.extend(named_area("scrollbar-y"));
        scrollbar_y
            .style
            .push(declaration(sm::StyleProperty::Width, px(14.0)));
        let mut scrollbar_x = element("scrollbar-x", "div", Vec::new());
        scrollbar_x.style.extend(named_area("scrollbar-x"));
        scrollbar_x
            .style
            .push(declaration(sm::StyleProperty::Height, px(12.0)));

        let mut grid = element(
            "grid",
            "div",
            vec![
                sm::Node::Element(viewport),
                sm::Node::Element(scrollbar_y),
                sm::Node::Element(scrollbar_x),
            ],
        );
        grid.style.extend([
            declaration(sm::StyleProperty::Display, keyword("grid")),
            declaration(sm::StyleProperty::Width, px(viewport_w)),
            declaration(sm::StyleProperty::Height, px(viewport_h)),
            declaration(
                sm::StyleProperty::GridTemplateAreas,
                sm::StyleValue::GridAreas {
                    rows: vec![
                        vec![None, Some("scrollbar-y".to_owned())],
                        vec![Some("scrollbar-x".to_owned()), None],
                    ],
                },
            ),
            declaration(
                sm::StyleProperty::GridTemplateRows,
                sm::StyleValue::Tracks {
                    tracks: vec![
                        sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto),
                    ],
                },
            ),
            declaration(
                sm::StyleProperty::GridTemplateColumns,
                sm::StyleValue::Tracks {
                    tracks: vec![
                        sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                        sm::GridTrack::Keyword(sm::GridTrackKeyword::Auto),
                    ],
                },
            ),
        ]);

        let model = test_model(grid);
        let input = LayoutInput {
            component: "component".to_owned(),
            width: viewport_w,
            height: viewport_h,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let mut measurer = DeterministicTextMeasurer::default();
        let tree = layout_model(&model, &input, &mut measurer).expect("layout coreui grid");

        let grid_box = box_by_id(&tree, "grid");
        assert!(grid_box.unresolved.is_empty(), "{grid_box:?}");
        let y_box = box_by_id(&tree, "scrollbar-y");
        assert!(y_box.unresolved.is_empty(), "{y_box:?}");
        assert!((y_box.x - (viewport_w - 14.0)).abs() < 0.01, "{y_box:?}");
        assert!(y_box.y.abs() < 0.01, "{y_box:?}");
        assert!((y_box.width - 14.0).abs() < 0.01, "{y_box:?}");
        assert!(
            (y_box.height - (viewport_h - 12.0)).abs() < 0.01,
            "{y_box:?}"
        );

        let x_box = box_by_id(&tree, "scrollbar-x");
        assert!(x_box.unresolved.is_empty(), "{x_box:?}");
        assert!(x_box.x.abs() < 0.01, "{x_box:?}");
        assert!((x_box.y - (viewport_h - 12.0)).abs() < 0.01, "{x_box:?}");
        assert!(
            (x_box.width - (viewport_w - 14.0)).abs() < 0.01,
            "{x_box:?}"
        );
        assert!((x_box.height - 12.0).abs() < 0.01, "{x_box:?}");

        let vp_box = box_by_id(&tree, "viewport");
        assert!(vp_box.x.abs() < 0.01, "{vp_box:?}");
        assert!(vp_box.y.abs() < 0.01, "{vp_box:?}");
        assert!(
            (vp_box.width - (viewport_w - 14.0)).abs() < 0.01,
            "{vp_box:?}"
        );
        assert!(
            (vp_box.height - (viewport_h - 12.0)).abs() < 0.01,
            "{vp_box:?}"
        );
    }
}

#[test]
fn grid_template_areas_places_multi_cell_spanning_areas_and_named_edge_lines() {
    let line = |name: &str| sm::StyleValue::GridLine {
        name: name.to_owned(),
        index: None,
        span: false,
    };
    let mut header = element("header", "div", Vec::new());
    header.style.extend([
        declaration(sm::StyleProperty::GridRowStart, line("header")),
        declaration(sm::StyleProperty::GridColumnStart, line("header")),
        declaration(sm::StyleProperty::GridRowEnd, line("header")),
        declaration(sm::StyleProperty::GridColumnEnd, line("header")),
    ]);
    let mut nav = element("nav", "div", Vec::new());
    nav.style.extend([
        declaration(sm::StyleProperty::GridRowStart, line("nav")),
        declaration(sm::StyleProperty::GridColumnStart, line("nav")),
        declaration(sm::StyleProperty::GridRowEnd, line("nav")),
        declaration(sm::StyleProperty::GridColumnEnd, line("nav")),
    ]);
    let mut main = element("main", "div", Vec::new());
    main.style.extend([
        declaration(sm::StyleProperty::GridColumnStart, line("main-start")),
        declaration(sm::StyleProperty::GridColumnEnd, line("main-end")),
        declaration(sm::StyleProperty::GridRowStart, line("main-start")),
        declaration(sm::StyleProperty::GridRowEnd, line("main-end")),
    ]);
    let mut footer = element("footer", "div", Vec::new());
    footer.style.extend([
        declaration(sm::StyleProperty::GridColumnStart, line("footer")),
        declaration(sm::StyleProperty::GridColumnEnd, line("aside-start")),
        declaration(sm::StyleProperty::GridRowStart, line("footer")),
        declaration(sm::StyleProperty::GridRowEnd, line("footer")),
    ]);
    let mut aside = element("aside", "div", Vec::new());
    aside.style.extend([
        declaration(sm::StyleProperty::GridColumnStart, line("aside")),
        declaration(sm::StyleProperty::GridColumnEnd, line("aside")),
        declaration(sm::StyleProperty::GridRowStart, line("aside")),
        declaration(
            sm::StyleProperty::GridRowEnd,
            sm::StyleValue::GridLine {
                name: "aside-end".to_owned(),
                index: None,
                span: true,
            },
        ),
    ]);

    let mut grid = element(
        "grid",
        "div",
        vec![
            sm::Node::Element(header),
            sm::Node::Element(nav),
            sm::Node::Element(main),
            sm::Node::Element(footer),
            sm::Node::Element(aside),
        ],
    );
    grid.style.extend([
        declaration(sm::StyleProperty::Display, keyword("grid")),
        declaration(sm::StyleProperty::Width, px(300.0)),
        declaration(sm::StyleProperty::Height, px(180.0)),
        declaration(
            sm::StyleProperty::GridTemplateAreas,
            sm::StyleValue::GridAreas {
                rows: vec![
                    vec![
                        Some("header".to_owned()),
                        Some("header".to_owned()),
                        Some("header".to_owned()),
                    ],
                    vec![
                        Some("nav".to_owned()),
                        Some("main".to_owned()),
                        Some("aside".to_owned()),
                    ],
                    vec![
                        Some("nav".to_owned()),
                        Some("footer".to_owned()),
                        Some("aside".to_owned()),
                    ],
                ],
            },
        ),
        declaration(
            sm::StyleProperty::GridTemplateColumns,
            sm::StyleValue::Tracks {
                tracks: vec![
                    sm::GridTrack::Length(
                        sm::Length {
                            value: 80.0,
                            unit: sm::LengthUnit::Px,
                        }
                        .into(),
                    ),
                    sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                    sm::GridTrack::Length(
                        sm::Length {
                            value: 60.0,
                            unit: sm::LengthUnit::Px,
                        }
                        .into(),
                    ),
                ],
            },
        ),
        declaration(
            sm::StyleProperty::GridTemplateRows,
            sm::StyleValue::Tracks {
                tracks: vec![
                    sm::GridTrack::Length(
                        sm::Length {
                            value: 40.0,
                            unit: sm::LengthUnit::Px,
                        }
                        .into(),
                    ),
                    sm::GridTrack::Fraction(sm::FractionTrack { fr: 1.0 }),
                    sm::GridTrack::Length(
                        sm::Length {
                            value: 30.0,
                            unit: sm::LengthUnit::Px,
                        }
                        .into(),
                    ),
                ],
            },
        ),
    ]);

    let tree = layout_test_tree(grid);
    for (id, x, y, w, h) in [
        ("header", 0.0, 0.0, 300.0, 40.0),
        ("nav", 0.0, 40.0, 80.0, 140.0),
        ("main", 80.0, 40.0, 160.0, 110.0),
        ("footer", 80.0, 150.0, 160.0, 30.0),
        ("aside", 240.0, 40.0, 60.0, 140.0),
    ] {
        let item = box_by_id(&tree, id);
        assert!(item.unresolved.is_empty(), "{id}: {item:?}");
        assert!(
            (item.x - x).abs() < 0.01
                && (item.y - y).abs() < 0.01
                && (item.width - w).abs() < 0.01
                && (item.height - h).abs() < 0.01,
            "{id}: expected ({x}, {y}, {w}, {h}), got ({}, {}, {}, {})",
            item.x,
            item.y,
            item.width,
            item.height
        );
    }
}

#[test]
fn grid_template_areas_rejects_non_rectangular_and_keeps_unresolved_evidence() {
    let mut grid = test_grid(&["a", "b"]);
    grid.style.extend([
        declaration(
            sm::StyleProperty::GridTemplateAreas,
            sm::StyleValue::GridAreas {
                rows: vec![
                    vec![Some("a".to_owned()), Some("b".to_owned())],
                    vec![Some("a".to_owned()), Some("b".to_owned())],
                ],
            },
        ),
        // Non-rectangular L-shaped area must reject and clear the earlier valid value.
        declaration(
            sm::StyleProperty::GridTemplateAreas,
            sm::StyleValue::GridAreas {
                rows: vec![
                    vec![Some("a".to_owned()), Some("a".to_owned())],
                    vec![Some("a".to_owned()), None],
                ],
            },
        ),
    ]);
    let tree = layout_test_tree(grid);
    let grid_box = box_by_id(&tree, "grid");
    assert!(
        grid_box.unresolved.iter().any(|entry| entry
            == "gridTemplateAreas: Non-rectangular named grid area in grid-template-areas"),
        "{grid_box:?}"
    );
}

/// CSS Grid 1 §12.6: the rows of a grid without a height take the height of their contents,
/// also when the flex row around the grid is lower and the items clip their overflow.
#[test]
fn clipped_rows_of_a_centered_grid_keep_the_height_of_their_contents() {
    use sm::StyleProperty as P;
    let rows = |align: &str| {
        let line = |id: &str, height: f64| {
            let mut content = element(&format!("{id}-content"), "div", vec![]);
            content.style.push(declaration(P::Height, px(height)));
            let mut line = element(id, "div", vec![sm::Node::Element(content)]);
            line.style.extend([
                declaration(P::OverflowX, keyword("hidden")),
                declaration(P::OverflowY, keyword("hidden")),
            ]);
            sm::Node::Element(line)
        };
        let mut grid = element("grid", "div", vec![line("name", 17.5), line("mail", 16.0)]);
        grid.style.push(declaration(P::Display, keyword("grid")));
        let mut root = element("root", "div", vec![sm::Node::Element(grid)]);
        root.style.extend([
            declaration(P::Display, keyword("flex")),
            declaration(P::Direction, keyword("row")),
            declaration(P::AlignItems, keyword(align)),
            declaration(P::Height, px(32.0)),
        ]);
        let tree = layout_test_tree(root);
        ["grid", "name", "mail"].map(|id| box_by_id(&tree, id).height)
    };
    assert_eq!(rows("center"), [33.5, 17.5, 16.0]);
    // A stretched grid has the height of the row, so its clipped rows share it.
    let [grid, name, mail] = rows("stretch");
    assert_eq!((grid, name + mail), (32.0, 32.0));
}

#[test]
fn structured_inherit_uses_the_whole_grid_track_list_and_rejects_stale_tracks() {
    use sm::StyleProperty as P;
    for (property, flow) in [
        (P::GridTemplateColumns, "column"),
        (P::GridTemplateRows, "row"),
        (P::GridAutoColumns, "column"),
        (P::GridAutoRows, "row"),
    ] {
        let old = declaration(property, fixed_grid_tracks(&[23., 23., 23.]));
        let request = declaration(property, keyword("inherit"));
        let tracks = declaration(property, fixed_grid_tracks(&[50., 70., 50.]));
        let place = |parent: Vec<sm::StyleDeclaration>, child: Vec<sm::StyleDeclaration>| {
            let mut grid = test_grid(&["a", "b", "c"]);
            grid.style.push(declaration(P::GridAutoFlow, keyword(flow)));
            grid.style.extend(child);
            let mut root = element("parent", "div", vec![sm::Node::Element(grid)]);
            root.style = parent;
            let tree = layout_test_tree(root);
            let last = box_by_id(&tree, "c");
            let offset = if flow == "column" { last.x } else { last.y };
            (offset, box_by_id(&tree, "grid").unresolved.clone())
        };
        let parent = vec![old.clone(), tracks.clone()];
        let inherited = place(parent.clone(), vec![old.clone(), request.clone()]);
        assert_eq!(inherited, (120., vec![]), "{property:?}");
        assert_eq!(inherited, place(parent.clone(), vec![tracks.clone()]));
        assert_eq!(place(parent, vec![request.clone(), old.clone()]).0, 46.);
        let unknown = declaration(
            property,
            sm::StyleValue::Unresolved {
                text: "inherit".into(),
                reason: "unknown tracks".into(),
                refinement: None,
            },
        );
        let missing = place(vec![], vec![old.clone(), request.clone()]);
        assert_eq!(missing, place(vec![], vec![]));
        let failed = place(vec![tracks, unknown], vec![old, request]);
        assert_eq!(failed.0, missing.0);
        assert!(
            failed
                .1
                .iter()
                .any(|s| s.ends_with("no proven inherited value")),
            "{property:?}: {failed:?}"
        );
    }
}
