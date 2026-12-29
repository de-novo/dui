//! Compose places and choices: pages, tabs, toolbars, density and grids.
use super::*;

const TAB: &str = "scroll-facts.composeRules.tabPlace";

#[test]
fn a_tab_centers_its_content_and_needs_no_lookup_for_a_supplied_position() {
    let rows = checked(vec![call(
        TAB,
        json!([{
            "rule":{"gives":{"width":"width","offset":"offset"}},
            "read":[{"value":{"currentTabPosition":{"left":1.125,"width":53,"contentWidth":22},
                "matchContentSize":true}}],
            "around":unused(),"like":like()
        }]),
    )]);
    let gives = &value(&rows[0])["gives"];
    assert_eq!(gives[0]["value"], 22);
    assert_eq!(gives[1]["value"]["x"], dp(16.625));
}

#[test]
fn a_page_preserves_opaque_arguments_and_a_fixed_zero_emits_the_shrink_reset() {
    let page = |size: V| {
        call_as(
            "page",
            "scroll-facts.composeRules.pages",
            json!([{
                "rule":{"gives":{"size":"height","fill":"fillHeight","shrink":"shrink"}},
                "read":[{"path":"pager","value":{"pageSize":size,"opaque":reference("opaque")}}],
                "like":like()
            }]),
        )
    };
    let mut steps = vec![
        hold("opaque", json!({"render":returns("render",undefined())})),
        set(reference("opaque"), "self", reference("opaque")),
        page(json!({"value":0})),
        same(reference("page.gives.0.value.opaque"), reference("opaque")),
        page(undefined()),
    ];
    for bad in [infinity(), below(), nan(), json!(null), json!("wrong")] {
        steps.push(page(bad));
    }
    let rows = run(steps);
    assert_eq!(rows[3], true);
    assert_eq!(
        list(&value(&rows[2])["gives"])[1..],
        [
            json!({"path":"height","value":0,"unit":"dp","on":"page"}),
            json!({"path":"shrink","value":0,"on":"page"})
        ]
    );
    assert_eq!(
        list(&value(&rows[4])["gives"])[1..],
        [json!({"path":"fillHeight","value":{"fraction":{"value":1}},"on":"page"})]
    );
    assert_eq!(rows.len(), 10);
    for row in &rows[5..] {
        assert!(message(row).contains("pageSize is not one number"), "{row}");
    }
}

#[test]
fn tab_lookup_uses_a_one_based_key_and_a_malformed_label_width_stays_unresolved() {
    let mark = |value: V, around: V| {
        call(
            TAB,
            json!([{"rule":{"tab":"position","gives":{"width":"w","offset":"off"}},
                "read":[{"value":value}],"around":around,"like":like()}]),
        )
    };
    let args = json!({"selectedTabIndex":{"value":2},"matchContentSize":true});
    let mut steps = vec![
        mark(
            args.clone(),
            returns("tabs", json!({"left":4,"width":40,"contentWidth":17})),
        ),
        calls("tabs"),
    ];
    for bad in unmeasured() {
        let position = json!({"left":0,"width":40,"contentWidth":bad});
        steps.push(mark(
            with(&args, json!({"currentTabPosition":position})),
            unused(),
        ));
        steps.push(mark(json!({"selectedTabIndex":bad}), unused()));
    }
    let rows = checked(steps);
    assert_eq!(value(&rows[0])["gives"][1]["value"]["x"]["value"], 15.5);
    let asked = keys(&rows[1]);
    assert!(!asked.is_empty() && asked.iter().all(|key| **key == "position@tab-3"));
    let (pairs, rest) = rows[2..].as_chunks::<2>();
    assert_eq!((pairs.len(), rest.len()), (4, 0));
    for [width, index] in pairs {
        assert!(message(width).contains("contentWidth is not one number"));
        assert!(message(index).contains("selectedTabIndex is not one number"));
    }
}

#[test]
fn the_second_toolbar_point_is_measured_only_when_the_primary_anchor_cannot_fit() {
    let menu = |y: i32, second: V| {
        call(
            "scroll-facts.toolbarRules.selectionToolbar",
            json!([{
                "rule":{"area":"area","toolbar":"toolbar","gives":"at","at":"anchor"},
                "like":like(),
                "around":looks_up_or("around",json!({"area":{"width":300,"height":80}}),
                    json!({"width":80,"height":20})),
                "given":looks_up("given",json!({"anchorAbove":{"dx":120,"dy":y},"anchorBelow":second}))
            }]),
        )
    };
    // The getter reports a point that nobody may read.
    let rows = checked(vec![
        menu(20, json!({"dx":{"$getter":unused()}})),
        menu(19, undefined()),
        menu(19, json!({"x":298,"y":43})),
        menu(19, json!({"x":nan(),"y":40})),
        menu(19, json!({"x":infinity(),"y":40})),
        menu(19, json!({"x":below(),"y":40})),
    ]);
    assert_eq!(value(&rows[0])["gives"][1]["value"], 0);
    assert!(message(&rows[1]).contains("do not include the point below the selection"));
    assert_eq!(value(&rows[2])["gives"][0]["value"], 220);
    for row in &rows[3..] {
        assert!(message(row).contains("below the selection is not one number"));
    }
}

#[test]
fn density_conversion_distinguishes_a_zero_line_signed_zero_scale_and_invalid_observations() {
    let rule =
        json!({"lines":["stroke"],"density":"density","shares":{"Super":0.5},"ascent":"ascent"});
    let hair = |path: &str, around: V| {
        call(
            "android-context.composeChoices.hairline",
            json!([{"rule":rule,"path":path,"around":around}]),
        )
    };
    let line = |scale: V| hair("stroke", returns("scale", scale));
    let shift = |scale: V| {
        call(
            "android-context.composeChoices.shiftOfAscent",
            json!([{"rule":rule,"name":"Super","args":{},
                "around":looks_up_or("ascent",json!({"ascent":7.5}),scale)}]),
        )
    };
    let mut steps = vec![
        hair("other", unused()),
        line(json!(0)),
        line(number("-0")),
        shift(json!(0)),
        shift(json!(2)),
    ];
    for bad in unmeasured().into_iter().chain([json!("2")]) {
        steps.extend([line(bad.clone()), shift(bad)]);
    }
    let rows = checked(steps);
    let results: Vec<_> = rows[..5].iter().map(|row| &value(row)["value"]).collect();
    assert_eq!(
        results,
        [&json!(0), &infinity(), &below(), &nan(), &json!(3.5)]
    );
    assert_eq!(rows[5..].len(), 10);
    for row in &rows[5..] {
        assert!(message(row).contains("density is not one number"), "{row}");
    }
}

#[test]
fn grid_counts_preserve_exceptional_division_and_reject_invalid_selected_measurements() {
    let grid = |room: V, size: V, name: &str| {
        call(
            "android-context.composeChoices.cells",
            json!([{
                "rule":{"name":"GridCells","sizes":{"Adaptive":"minSize","FixedSize":"size"},
                    "room":{"width":"w","height":"h"}},
                "args":{"size":size,"minSize":size},"name":name,
                "fact":{"value":{"columns":{"api":format!("GridCells.{name}")},
                    "contentPadding.top":nan()}},
                "around":returns("room",room)
            }]),
        )
    };
    let mut steps = vec![
        grid(json!(10), json!(0), "Adaptive"),
        grid(json!(0), json!(0), "Adaptive"),
        grid(json!(10), json!(0), "FixedSize"),
        grid(json!(12), json!(20), "FixedSize"),
    ];
    for bad in unmeasured() {
        steps.push(grid(bad.clone(), json!(30), "Adaptive"));
        steps.push(grid(json!(60), bad, "Adaptive"));
    }
    steps.push(calls("room"));
    let mut rows = run(steps);
    let asked = rows.pop().expect("calls");
    assert!(!keys(&asked).is_empty() && keys(&asked).iter().all(|key| **key == "w"));
    assert_eq!(value(&rows[0])["count"], infinity());
    assert_eq!(value(&rows[1])["count"], nan());
    assert_eq!(rows[2]["error"]["name"], "RangeError");
    assert_eq!(value(&rows[3]), &json!({"cells":"Sizes","sizes":[dp(12)]}));
    let (pairs, rest) = rows[4..].as_chunks::<2>();
    assert_eq!((pairs.len(), rest.len()), (4, 0));
    for [room, size] in pairs {
        assert!(message(room).contains("w is not one number"));
        assert!(message(size).contains("minSize is not one number"));
    }
}

#[test]
fn window_layout_popup_and_inset_failures_name_the_selected_measurement() {
    let width = |enabled: bool, around: V| {
        call(
            "scroll-facts.composeRules.windowWidth",
            json!([{"rule":{"widest":"preferred","on":"window","gives":"size"},
                "given":returns("given",json!(enabled)),"around":around,"like":like()}]),
        )
    };
    let insets = |left: V, right: V| {
        call(
            "android-context.composeChoices.insets",
            json!([{"rule":{"of":["system"],"edges":["start"],"direction":"dir"},
                "around":looks_up_or("insets",json!({"dir":"rtl"}),json!({"left":left,"right":right}))}]),
        )
    };
    let mut steps = vec![
        width(false, unused()),
        width(true, returns("width", json!(0))),
    ];
    for bad in unmeasured() {
        let read =
            json!([{"path":"layout","value":{"result":{"width":10,"height":20,"x":4,"y":bad}}}]);
        steps.extend([
            width(true, returns("width", bad.clone())),
            call(
                "scroll-facts.composeRules.layoutResult",
                json!([{"read":read,"rule":{},"like":like()}]),
            ),
            call(
                "scroll-facts.composeRules.popupPlace",
                json!([{"read":read,"rule":{},"around":unused(),"like":like()}]),
            ),
            insets(bad.clone(), json!(9)),
            insets(json!(2), bad),
        ]);
    }
    let rows = checked(steps);
    assert_eq!(value(&rows[0]), &json!({}));
    assert_eq!(
        value(&rows[1])["gives"],
        json!([{"path":"size","on":"window","value":{"max":dp(0)}}])
    );
    let (cases, rest) = rows[2..].as_chunks::<5>();
    assert_eq!((cases.len(), rest.len()), (4, 0));
    for ([width, layout, popup, left, right], bad) in cases.iter().zip(unmeasured()) {
        assert!(message(width).contains("preferred is not one number"));
        assert!(message(layout).contains("do not include the size and the place"));
        assert!(message(popup).contains("y is not one number"));
        assert_eq!(value(left), &json!({"right":dp(9)}));
        if bad == undefined() {
            assert_eq!(value(right)["right"]["value"], 0);
        } else {
            assert!(message(right).contains("an inset is not one number"));
        }
    }
}
