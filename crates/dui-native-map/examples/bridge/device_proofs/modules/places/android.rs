//! Window limits, cutouts, launcher cells and orientation on Android.
use super::*;

fn android(path: &str, value: V) -> V {
    json!({"platform":"Android","path":format!("R.attr.{path}"),"value":value})
}
fn screen(width: V, height: V) -> V {
    json!({"platform":"Android","path":"android.util.DisplayMetrics.size",
        "value":{"width":width,"height":height}})
}

#[test]
fn a_duplicate_minimum_uses_the_last_matching_value_but_retains_the_first_source() {
    let limits = json!([
        with(
            &android("windowMinWidthMajor", nan()),
            json!({"from":reference("from"),"owner":"Window"})
        ),
        android("windowMinWidthMinor", json!(60)),
        with(
            &android("windowMinWidthMinor", json!("75")),
            json!({"unit":"percent"})
        )
    ]);
    let rows = run(vec![
        hold("from", json!({"file":"window.xml"})),
        surrounded_as(
            "good",
            limits.clone(),
            json!([screen(json!(300), json!(500))]),
        ),
        same(reference("good.0.from"), reference("from")),
        surrounded_as("bad", limits, json!([screen(json!(500), json!(500))])),
        same(reference("bad.0.from"), reference("from")),
    ]);
    let good = list(value(&rows[1]));
    assert_eq!(good.len(), 1);
    assert_eq!((&rows[2], &rows[4]), (&json!(true), &json!(true)));
    assert_eq!(good[0]["owner"], "Window");
    assert_eq!(good[0]["path"], "R.attr.minWidth");
    assert_eq!(good[0]["unit"], "dp");
    assert_eq!(good[0]["value"], 225);
    assert_eq!(
        problem(&rows[3]),
        "R.attr.windowMinWidthMajor is not one number"
    );
    assert!(absent(&value(&rows[3])[0], "value"));
}

#[test]
fn strict_dimensions_reject_missing_and_exceptional_numbers_while_percentages_preserve_js_arithmetic()
 {
    let one = |value: V, unit: &str| {
        surrounded(
            json!([with(
                &android("windowMinWidthMinor", value),
                json!({"unit":unit})
            )]),
            json!([screen(json!(200), json!(300))]),
        )
    };
    let refused = [
        undefined(),
        json!(null),
        nan(),
        infinity(),
        below(),
        json!({"value":infinity()}),
        json!("20"),
    ];
    let shares = [
        (nan(), nan()),
        (infinity(), infinity()),
        (below(), below()),
        (json!("bad"), nan()),
        (undefined(), nan()),
        (json!(null), json!(0)),
    ];
    let heights = [undefined(), json!(null), nan(), infinity(), below()];
    let rows = run(refused.iter().map(|bad| one(bad.clone(), "dp")).collect());
    for row in &rows {
        assert_eq!(problem(row), "R.attr.windowMinWidthMinor is not one number");
    }
    let mut steps: Vec<_> = shares
        .iter()
        .map(|(share, _)| one(share.clone(), "percent"))
        .collect();
    steps.push(one(json!({"value":7}), "dp"));
    let rows = run(steps);
    for (row, (share, expected)) in rows.iter().zip(&shares) {
        // The result holds the number itself, also when it is not finite.
        assert_eq!(&value(row)[0]["value"], expected, "{share}");
    }
    assert_eq!(value(&rows[shares.len()])[0]["value"], 7);
    let rows = run(heights
        .iter()
        .map(|bad| {
            surrounded(
                json!([android("maxAspectRatio", json!(2))]),
                json!([screen(json!(200), bad.clone())]),
            )
        })
        .collect());
    for row in &rows {
        assert_eq!(problem(row), "height is not one number");
    }
}

#[test]
fn disabled_window_rules_never_request_geometry_and_a_cutout_reads_bars_only_for_default_mode() {
    let fixed = |given: V, around: V, rule: V| json!([{"rule":rule,"like":like(),"around":around,"given":returns("given",given)}]);
    let cutout = |mode: &str, around: V| {
        surrounded(
            json!([android("windowLayoutInDisplayCutoutMode", json!(mode))]),
            around,
        )
    };
    let size = screen(json!(200), json!(300));
    let cut = json!({"platform":"Android","path":"android.view.WindowInsets.displayCutout",
        "value":{"left":6,"top":8}});
    let rows = checked(vec![
        call(
            "android-context.androidWindowRules.betweenBars",
            fixed(json!(false), unused(), json!({})),
        ),
        call(
            "android-context.androidWindowRules.cutout",
            fixed(json!("always"), unused(), json!({})),
        ),
        call(
            "android-context.androidWindowRules.freeWindow",
            fixed(
                json!(false),
                returns("around", json!(false)),
                json!({"mode":"mode"}),
            ),
        ),
        calls("around"),
        cutout("default", json!([size])),
        cutout("shortEdges", json!([cut, size])),
    ]);
    for row in &rows[..3] {
        assert_eq!(value(row), &json!({}));
    }
    assert_eq!(keys(&rows[3]), ["mode"]);
    assert!(problem(&rows[4]).ends_with("do not include android.view.WindowInsets.displayCutout"));
    let edge = &value(&rows[5])[0];
    assert_eq!(edge["path"], "R.attr.paddingLeft");
    assert_eq!(edge["value"], 6);
}

#[test]
fn a_bad_second_measurement_cannot_leave_a_partial_set_of_launcher_or_inset_writes() {
    let mut steps = vec![];
    for bad in [nan(), infinity(), below(), json!(null), json!("bad")] {
        steps.push(surrounded(
            json!([
                android("targetCellWidth", json!(3)),
                android("targetCellHeight", json!(1))
            ]),
            json!([{"platform":"Android","path":"android.appwidget.AppWidgetManager.cellSize",
                "value":{"width":60,"height":bad}}]),
        ));
        steps.push(surrounded(
            json!([android("windowOptOutEdgeToEdgeEnforcement", json!(true))]),
            json!([{"platform":"Android","path":"android.view.WindowInsets.systemBars",
                "value":{"top":24,"bottom":bad}}]),
        ));
    }
    let rows = run(steps);
    let (pairs, rest) = rows.as_chunks::<2>();
    assert_eq!((pairs.len(), rest.len()), (5, 0));
    for [cells, bars] in pairs {
        let problems: Vec<_> = list(value(cells)).iter().map(|f| &f["problem"]).collect();
        assert_eq!(
            problems,
            ["height is not one number", "height is not one number"]
        );
        assert_eq!(problem(bars), "bottom is not one number");
        assert!(absent(&value(bars)[0], "value"));
    }
}

#[test]
fn window_orientation_suppresses_conflicting_ratios_and_ratio_arithmetic_keeps_exceptional_results()
{
    let turned = |value: V| vec![android("screenOrientation", value)];
    let cases = [
        (json!("2"), json!("1.5"), vec![], json!([300, 600])),
        (json!(2), json!(1.5), turned(undefined()), json!([])),
        (
            json!(2),
            json!(1.5),
            turned(json!("reverseLANDSCAPE")),
            json!([400, 200]),
        ),
        (infinity(), nan(), vec![], json!([0, 800])),
        (undefined(), below(), vec![], json!([400, below()])),
        (nan(), infinity(), vec![], json!([400, 800])),
    ];
    let rows = run(cases
        .iter()
        .map(|(min, max, extras, _)| {
            let mut facts = vec![
                android("minAspectRatio", min.clone()),
                android("maxAspectRatio", max.clone()),
            ];
            facts.extend(extras.clone());
            surrounded(json!(facts), json!([screen(json!(400), json!(800))]))
        })
        .collect());
    for (row, (min, max, _, expected)) in rows.iter().zip(&cases) {
        let values: Vec<_> = list(value(row))
            .iter()
            .map(|fact| fact.get("value").cloned().unwrap_or_else(undefined))
            .collect();
        assert_eq!(&json!(values), expected, "{min} {max}");
    }
}
