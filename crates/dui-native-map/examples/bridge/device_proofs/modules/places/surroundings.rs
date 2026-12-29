//! Facts that need the measured surroundings: scrolling, insets and clips.
use super::*;

#[test]
fn the_declared_scroll_axis_wins_before_direction_and_density_are_requested() {
    let compose = |path: &str, value: V| json!({"platform":"Compose","path":format!("androidx.compose.{path}"),"value":value});
    let moved = with(
        &compose("foundation.ScrollState.scrollTo", json!(9)),
        json!({"from":reference("from"),"owner":"row","unit":"px"}),
    );
    let row = compose("foundation.ScrollKt.horizontalScroll", json!(true));
    let column = compose("foundation.ScrollKt.verticalScroll", json!(true));
    let rtl = compose(
        "ui.platform.CompositionLocalsKt.LocalLayoutDirection",
        json!("rtl"),
    );
    let density = compose("ui.platform.CompositionLocalsKt.LocalDensity", json!(2));
    let rows = run(vec![
        hold("from", json!({"file":"List.kt"})),
        surrounded_as("down", json!([moved, row, column]), json!([density])),
        same(reference("down.0.from"), reference("from")),
        surrounded_as("across", json!([moved, row]), json!([rtl])),
        same(reference("across.0.from"), reference("from")),
        call(
            "surroundings.withSurroundings",
            json!([[with(&moved, json!({"value":0})), row]]),
        ),
    ]);
    let vertical = &value(&rows[1])[0];
    assert_eq!(
        vertical["model"],
        json!({"property":"initialScrollOffsetY","value":{"kind":"length","unit":"dp","value":4.5}})
    );
    assert_eq!((&rows[2], &rows[4]), (&json!(true), &json!(true)));
    assert_eq!(vertical["owner"], "row");
    assert!(absent(vertical, "unit"));
    assert_eq!(
        problem(&rows[3]),
        "The content begins at the right, and the facts do not include its width"
    );
    let failed = &value(&rows[3])[0];
    assert!(absent(failed, "value") && absent(failed, "model"));
    assert_eq!(value(&rows[5]), &json!([row]));
}

#[test]
fn an_anchor_consumes_only_the_last_padding_and_preserves_unrelated_edges() {
    let anchor = with(
        &flutter("widgets.Viewport.anchor", json!(0.5)),
        json!({"from":reference("from")}),
    );
    let viewport = flutter("widgets.ScrollMetrics.viewportDimension", json!(65));
    let padding = |top: V| flutter("widgets.Padding.padding", json!({"top":top,"right":dp(4)}));
    let earlier = padding(json!(9));
    let rows = run(vec![
        hold("from", json!({"file":"view.dart"})),
        surrounded_as(
            "good",
            json!([earlier, anchor, padding(json!(3))]),
            json!([viewport]),
        ),
        same(reference("good.1.from"), reference("from")),
        surrounded_as("bad", json!([anchor, padding(nan())]), json!([viewport])),
        same(reference("bad.0.from"), reference("from")),
    ]);
    let good = value(&rows[1]);
    assert_eq!(good[0], earlier);
    assert_eq!(good[1]["value"], json!({"top":dp(35.5),"right":dp(4)}));
    assert_eq!((&rows[2], &rows[4]), (&json!(true), &json!(true)));
    assert_eq!(problem(&rows[3]), "padding is not one number");
    assert_eq!(value(&rows[3])[1]["value"]["top"], nan());
}

#[test]
fn the_screen_scope_is_checked_only_when_requested_and_before_the_minimum() {
    let scaffold = |on: bool| flutter("material.Scaffold.primary", json!(on));
    let media = |value: V| flutter("widgets.MediaQueryData.padding", value);
    let rows = run(vec![
        call("surroundings.withSurroundings", json!([[scaffold(false)]])),
        surrounded(
            json!([scaffold(true)]),
            json!([media(json!({"top":6,"bottom":14}))]),
        ),
        surrounded(
            json!([flutter("widgets.SafeArea.minimum", json!({"left":"wrong"}))]),
            json!([media(json!({"right":infinity()}))]),
        ),
    ]);
    assert_eq!(value(&rows[0]), &json!([]));
    let part = &value(&rows[1])[0];
    assert_eq!(part["on"], "appBar");
    assert_eq!(part["value"], json!({"top":dp(6)}));
    assert_eq!(
        problem(&rows[2]),
        "widgets.MediaQueryData.padding is not four lengths"
    );
    assert!(absent(&value(&rows[2])[0], "value"));
}

#[test]
fn a_carousel_retains_the_controller_source_and_reads_across_a_group_boundary() {
    let facts = || {
        json!([
            with(
                &flutter("material.CarouselController.initialItem", json!(2)),
                json!({"from":reference("from")})
            ),
            flutter("material.CarouselView.itemExtent", json!(1))
        ])
    };
    let around = json!([flutter(
        "widgets.ScrollMetrics.viewportDimension",
        json!(258)
    )]);
    let steps = || {
        vec![
            hold("from", json!({"file":"gallery.dart"})),
            surrounded_as("out", facts(), around.clone()),
        ]
    };
    let rows = run(steps());
    let sizes: Vec<_> = list(value(&rows[1]))
        .iter()
        .enumerate()
        .filter(|(_, fact)| fact["path"] == "widgets.SizedBox.width")
        .collect();
    assert_eq!(sizes.len(), 258);
    assert_eq!(sizes[0].1["on"], "item-3");
    let (index, last) = sizes[257];
    assert_eq!(last["on"], "item-260");
    assert_eq!(last["unit"], "dp");
    assert_eq!(last["value"], 1);
    // The place of the last size is known only after the first run.
    let mut again = steps();
    again.push(same(
        reference(&format!("out.{index}.from")),
        reference("from"),
    ));
    let again = run(again);
    assert_eq!(again[1], rows[1]);
    assert_eq!(again[2], true);
}

#[test]
fn a_clip_takes_the_radius_only_after_a_positive_overlap_resolves() {
    let clip = flutter(
        "widgets.SliverClipRRect.clipOverlap",
        json!("preserveShape"),
    );
    let radius = flutter(
        "widgets.SliverClipRRect.borderRadius",
        json!({"topRight.y":10}),
    );
    let case = |overlap: V| {
        surrounded(
            json!([clip, radius]),
            json!([
                flutter("rendering.SliverConstraints.crossAxisExtent", json!(100)),
                flutter("rendering.SliverGeometry.scrollExtent", json!(40)),
                flutter("rendering.SliverConstraints.scrollOffset", json!(0)),
                flutter("rendering.SliverConstraints.overlap", overlap)
            ]),
        )
    };
    let rows = run(vec![case(json!(0)), case(json!(50)), case(json!("bad"))]);
    assert_eq!(value(&rows[0]), &json!([radius]));
    let visible = list(value(&rows[1]));
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0]["value"]["roundRect"]["rect"]["top"], 30);
    assert_eq!(
        problem(&rows[2]),
        "rendering.SliverConstraints.overlap is not one number"
    );
    assert_eq!(value(&rows[2])[1], radius);
}

#[test]
fn a_physical_bound_distinguishes_the_infinity_keyword_from_division_by_zero() {
    let rows = run(vec![surrounded(
        json!([
            flutter("dart:ui.ViewConstraints.minWidth", json!(4)),
            flutter("dart:ui.ViewConstraints.maxWidth", json!("infinity"))
        ]),
        json!([flutter(
            "widgets.MediaQueryData.devicePixelRatio",
            number("-0")
        )]),
    )]);
    assert_eq!(
        value(&rows[0])[0]["value"],
        json!({"minWidth":dp(below()),"maxWidth":{"value":"infinity"}})
    );
}

#[test]
fn a_physical_inset_needs_a_scale_and_yields_to_an_explicit_logical_inset() {
    let top = with(
        &flutter("widgets.SafeArea.top", json!(true)),
        json!({"from":reference("from")}),
    );
    let logical = flutter("widgets.MediaQueryData.padding", json!({"top":7}));
    let convert = |value: V, scale: V, more: &[V]| {
        let mut around = more.to_vec();
        around.push(flutter("dart:ui.FlutterView.padding", json!({"top":value})));
        around.push(flutter("widgets.MediaQueryData.devicePixelRatio", scale));
        surrounded_as("row", json!([top]), json!(around))
    };
    let mut steps = vec![
        hold("from", json!({"file":"view.dart"})),
        convert(json!(72), json!(3), &[]),
        same(reference("row.0.from"), reference("from")),
        convert(infinity(), json!(3), &[logical]),
        convert(json!("bad"), json!(3), &[]),
    ];
    for scale in [undefined(), nan(), json!(0), number("-0")] {
        steps.push(convert(json!(72), scale, &[]));
    }
    for bad in [infinity(), below(), nan()] {
        steps.push(convert(bad, json!(3), &[]));
    }
    let rows = run(steps);
    assert_eq!(value(&rows[1])[0]["value"]["top"]["value"], 24);
    assert_eq!(rows[2], true);
    assert_eq!(value(&rows[3])[0]["value"]["top"]["value"], 7);
    assert_eq!(problem(&rows[4]), "measurement is not one number");
    for row in &rows[5..9] {
        assert!(problem(row).contains("do not include widgets.MediaQueryData.padding"));
    }
    assert_eq!(rows[9..].len(), 3);
    for row in &rows[9..] {
        assert!(problem(row).contains("not four lengths"));
    }
}
