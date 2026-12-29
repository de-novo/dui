//! GTK sizes that depend on measured children, and their failures.
use super::*;

/// The GTK rules of the surroundings table.
fn rule(matches: impl Fn(&V) -> bool) -> V {
    let table: V = serde_json::from_str(include_str!(
        "../../../../../../../rules/input/native-surroundings.v1.json"
    ))
    .expect("rules");
    list(&table["platforms"]["GTK"]["rules"])
        .iter()
        .find(|rule| matches(rule))
        .expect("a GTK rule")
        .clone()
}
fn tracks(widths: V, gap: V, homogeneous: bool, log: &str) -> V {
    let rule = rule(|rule| rule["by"] == "fittingColumns" && rule["even"] == true);
    let text = |value: &V| value.as_str().expect("name").to_owned();
    let mut given = json!({ "homogeneous": homogeneous });
    given[text(&rule["limits"][0])] = json!(1);
    given[text(&rule["limits"][1])] = json!(100);
    let mut room = json!({});
    room[text(&rule["room"])] = json!(100);
    call(
        "gtk-context.gtkSizeRules.fittingColumns",
        json!([{
            "rule":rule,"like":like(),"given":looks_up("given",given),
            "around":looks_up_or("around",room,widths),"near":returns(log,gap)
        }]),
    )
}
fn count(reply: &V) -> usize {
    list(&value(reply)["gives"][1]["model"]["value"]["tracks"]).len()
}

#[test]
fn fitting_columns_converts_every_width_and_never_drops_a_failed_measurement() {
    let even = |widths: V, gap: V| tracks(widths, gap, true, "gap");
    let refused = [json!("bad"), json!({}), undefined(), nan()];
    let counted = [
        (json!("29.5"), 3),
        (json!(" 22 "), 4),
        (json!("0x20"), 3),
        (json!([2]), 50),
        (infinity(), 1),
        (below(), 100),
        (json!(true), 100),
        (json!(null), 100),
    ];
    let mut steps: Vec<_> = refused
        .iter()
        .map(|width| even(json!([1, width]), json!(0)))
        .collect();
    steps.extend(
        counted
            .iter()
            .map(|(width, _)| even(json!([1, width]), json!(0))),
    );
    steps.push(even(json!([10]), json!("2")));
    steps.push(even(json!([10]), json!("bad")));
    let rows = run(steps);
    for row in &rows[..4] {
        assert_eq!(
            row,
            &json!({"error":{"name":"RangeError","message":"Invalid array length"}})
        );
    }
    for (row, (width, expected)) in rows[4..].iter().zip(&counted) {
        assert_eq!(count(row), *expected, "{width}");
    }
    assert_eq!(count(&rows[12]), 1002 / 102);
    assert_eq!(rows[13]["error"]["name"], "RangeError");
}

#[test]
fn flow_box_checks_the_original_list_before_asking_about_spacing() {
    let uneven = |widths: V| tracks(widths, json!(0), false, "gap");
    let rows = run(vec![
        uneven(json!([1, "1"])),
        uneven(json!([{}, {}])),
        uneven(json!([null, undefined()])),
        uneven(json!([nan(), 0])),
        uneven(json!([])),
        calls("gap"),
        hold("one", json!([5])),
        uneven(json!([reference("one"), reference("one")])),
        calls("gap"),
    ]);
    for row in &rows[..4] {
        assert!(message(row).contains("Children of different widths"));
    }
    assert!(message(&rows[4]).contains("is not a list of widths"));
    assert_eq!(rows[5], json!([]));
    assert_eq!(count(&rows[7]), 20);
    assert_eq!(keys(&rows[8]).last().expect("a call"), &"column-spacing");
}

#[test]
fn tree_columns_propagate_nan_and_infinities_to_the_caller() {
    let rule = rule(|rule| rule["by"] == "columnWidth");
    let cases = [
        (undefined(), nan()),
        (nan(), nan()),
        (json!("bad"), nan()),
        (infinity(), infinity()),
        (below(), json!(4.5)),
    ];
    let rows = run(cases
        .iter()
        .map(|(width, _)| {
            call(
                "gtk-context.gtkSizeRules.columnWidth",
                json!([{"rule":rule,"like":like(),"given":returns("given",json!("autosize")),
                    "near":returns("near",undefined()),
                    "around":returns("around",json!([1,4.5,width]))}]),
            )
        })
        .collect());
    for (row, (width, expected)) in rows.iter().zip(&cases) {
        assert_eq!(&value(row)["gives"][0]["value"], expected, "{width}");
    }
}

#[test]
fn a_broken_row_leaves_a_named_gap_at_the_original_fact() {
    let rows = run(vec![
        hold("source", json!({"file":"view.ui"})),
        surrounded_as(
            "out",
            json!([{"platform":"GTK","path":"CellView.cell-area-context","value":true,
                "from":reference("source")}]),
            json!([{"platform":"GTK","path":"CellAreaContext.cell-widths","value":[[12],null]}]),
        ),
        same(reference("out.0.from"), reference("source")),
    ]);
    assert_eq!(rows[2], true);
    assert!(absent(&value(&rows[1])[0], "value"));
    assert_eq!(
        problem(&rows[1]),
        "CellAreaContext.cell-widths is not a list of rows of widths"
    );
}

#[test]
fn a_bad_second_size_preserves_the_first_callback_and_rejects_the_whole_fact() {
    let cases = [
        ("sameSize", json!([{"width":12,"height":"bad"}])),
        ("sharedCells", json!([[12, infinity()]])),
    ];
    for (by, sizes) in cases {
        let rule = rule(|rule| rule["by"] == by);
        let rows = run(vec![
            call_as(
                "failed",
                &format!("gtk-context.gtkSizeRules.{by}"),
                json!([{
                    "rule":rule,"read":[{"path":rule["inputs"][0]}],
                    "given":returns("given",json!("both")),"around":returns("around",sizes),
                    "like":returns("record",json!(1))
                }]),
            ),
            is_missing("failed"),
            calls("record"),
        ]);
        message(&rows[0]);
        assert_eq!(value(&rows[1]), true, "{by}");
        let gives = rule["gives"].get("width").unwrap_or(&rule["gives"]);
        let written = list(&rows[2]);
        assert_eq!(written.len(), 1, "{by}");
        assert_eq!(list(&written[0])[..2], [gives.clone(), json!(12)]);
    }
}

#[test]
fn the_divider_uses_the_supplied_position_and_consumes_it_only_after_resolving_the_resize() {
    let rule = rule(|rule| rule["by"] == "panedChange");
    let mut now = json!({});
    now[rule["now"].as_str().expect("now")] = json!(12);
    let read = |position: V, end: bool| {
        call(
            "gtk-context.gtkSizeRules.panedChange",
            json!([{
                "rule":rule,"like":like(),
                "given":looks_up_or("given",json!({"resize-start-child":true}),json!(end)),
                "near":returns("near",position),"around":looks_up_or("around",now.clone(),json!(3)),
                "take":returns("take",undefined())
            }]),
        )
    };
    let rows = run(vec![
        read(json!("2.5"), false),
        read(json!("bad"), false),
        read(json!(2), true),
        calls("take"),
    ]);
    assert_eq!(value(&rows[0])["gives"][0]["value"], 2.512 - 3.0);
    assert_eq!(value(&rows[1])["gives"][0]["value"], nan());
    assert!(message(&rows[2]).contains("share the change"));
    assert_eq!(keys(&rows[3]), ["position", "position"]);
}

#[test]
fn a_fixed_column_count_needs_no_child_measurements() {
    let rows = checked(vec![call(
        "gtk-context.gtkSizeRules.fittingColumns",
        json!([{
            "rule":{"limits":["low","high"],"gives":"columns"},
            "given":looks_up_or("given",json!({"columns":undefined()}),json!(3)),
            "near":unused(),"around":unused(),"like":like()
        }]),
    )]);
    assert_eq!(count(&rows[0]), 3);
}
