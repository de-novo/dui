use super::*;

fn read(action: Action, raw: &str) -> Option<F> {
    action.read(&serde_json::from_str(raw).expect("declaration"))
}

#[test]
fn last_transform_part_wins_before_checking_the_order() {
    let parts = r#"{"kind":"viewTransform","entries":[{"part":"scaleX","value":0},{"part":"rotate","value":90},{"part":"scaleX","value":1},{"part":"translateY","value":-4,"unit":"sp"}]}"#;
    let plan = read(Action::Group, parts).expect("source");
    assert_eq!(plan.at("source").number(), Some(3.));
    let [scale, rotate, translate] = plan.at("value").at("operations").items() else {
        panic!("three operations")
    };
    assert_eq!(scale.at("scale").at("x").number(), Some(1.));
    assert_eq!(rotate.at("rotate").at("degrees").number(), Some(90.));
    assert_eq!(translate.at("translate").at("y"), &length(-4., "sp"));
    assert_eq!(translate.at("translate").at("x"), &length(0., "px"));
    for (from, to) in [("1}", "2}"), ("sp", "percent")] {
        assert_eq!(
            read(Action::Group, &parts.replace(from, to))
                .expect("source")
                .at("value"),
            &F::Null
        );
    }
}

#[test]
fn declaration_and_inventory_have_different_order_after_a_stronger_write() {
    let input = r#"[{"property":"a","default":true},{"property":"b"},{"property":"a","precedence":1},{"property":"a","precedence":1}]"#;
    let plan = read(Action::Winners, input).expect("winners");
    let kept = plan.at("kept").items();
    assert_eq!(kept[0].string("property"), Some("b"));
    assert_eq!(kept[1].at("index").number(), Some(2.));
    assert_eq!(
        plan.at("ties").items()[0],
        F::List(vec![F::numeric(2.), F::numeric(3.)])
    );
    let inventory = read(Action::Inventory, input).expect("inventory");
    assert_eq!(
        inventory.at("kept").items()[0].at("index").number(),
        Some(2.)
    );
    assert!(inventory.at("ties").items().is_empty());
}

#[test]
fn missing_and_zero_are_distinct_for_shadows_axes_and_factors() {
    let v = r#"{"kind":"labelShadow","entries":[{"part":"color","value":null,"clear":true}]}"#;
    let clear = read(Action::Group, v).expect("clear");
    assert_eq!(clear.at("value").at("layers"), &F::List(vec![]));
    assert_eq!(
        read(Action::Group, &v.replace("true", "false"))
            .expect("source")
            .at("value"),
        &F::Null
    );
    let v = r#"{"kind":"opacityProduct","entries":[{"part":"widget","value":0}]}"#;
    assert_eq!(
        read(Action::Group, v)
            .expect("opacity")
            .at("value")
            .at("value")
            .number(),
        Some(0.)
    );
    assert!(read(Action::Group, &v.replace('0', "null")).is_none());
    let v = r#"{"kind":"fontAxisSet","entries":[{"part":"*","value":{"wght":0}},{"part":"wdth","value":50}]}"#;
    assert!(read(Action::Group, v).is_some());
    assert!(read(Action::Group, &v.replace("wght", "bad")).is_none());
}

#[test]
fn every_member_of_a_shadow_stack_must_be_valid() {
    let raw = r#"{"kind":"cssShadows","unit":"px","value":[{"x":0,"y":3,"blur":0},{"x":1,"y":-2,"blur":3,"color":[0,128,255,200]}]}"#;
    let v = read(Action::Value, raw).expect("shadows");
    let layers = v.at("layers").items();
    assert_eq!(layers[0].string("color"), Some("#0080ffc8"));
    assert!(!layers[1].has("color"));
    assert!(read(Action::Value, &raw.replace("128", "128.5")).is_none());
    assert!(read(Action::Value, &raw.replace("255", "256")).is_none());
    assert!(read(Action::Value, &raw.replace("px", "dp")).is_none());
}

#[test]
fn contextual_conditions_keep_the_documented_reason() {
    let v = r#"{"inputs":["a","b"],"condition":{"when":{"atLeast":2},"as":"none"},"refs":[{"known":true,"value":2}]}"#;
    assert!(yes(
        &read(Action::Context, v).expect("override"),
        "substitute"
    ));
    assert_eq!(
        read(Action::Context, &v.replace("true", "false"))
            .expect("gap")
            .string("reason"),
        Some("Its meaning depends on a and b, which is unresolved")
    );
    assert!(read(Action::Context, &v.replace("value\":2", "value\":1")).is_none());
}

#[test]
fn direct_write_couples_the_declared_property_and_accepted_value() {
    let input = r#"{"input":"Android/R.attr.alpha","value":0.25}"#;
    let answer = read(Action::Write, input).expect("opacity");
    let style = answer.at("style");
    assert_eq!(style.string("property"), Some("opacity"));
    assert_eq!(style.at("value").at("value").number(), Some(0.25));
    for invalid in ["null", "-1", "true", "[]"] {
        assert_eq!(read(Action::Write, &input.replace("0.25", invalid)), None);
    }
    assert_eq!(
        read(
            Action::Write,
            r#"{"input":"Android/R.attr.alpha","value":0.25,"unit":"sp"}"#
        ),
        None
    );
}

#[test]
fn physical_writes_and_parent_cases_resolve_before_the_source_is_attached() {
    let request = r#"{"input":"Android/R.attr.childIndicatorStart","index":1,"direction":"rtl","value":3,"unit":"dp"}"#;
    let out = read(Action::Write, request).expect("length");
    assert_eq!(out.at("style").string("property"), Some("right"));
    let parent = r#"{"input":"Compose/androidx.compose.foundation.lazy.LazyListScope.stickyHeader","index":1,"choice":"row"}"#;
    let out = read(Action::Write, parent).expect("sticky offset");
    assert_eq!(out.at("style").string("property"), Some("left"));
    assert_eq!(out.at("style").at("value").string("unit"), Some("dp"));
    assert_eq!(read(Action::Write, &parent.replace("row", "unknown")), None);
}

#[test]
fn explicit_reset_remains_visible_while_ordinary_missing_values_do_not() {
    let plan=read(Action::Sources,r#"{"facts":[{"input":"Android/R.attr.alpha","absent":true},{"input":"iOS/QuartzCore.CALayer.shadowPath","absent":true}],"others":[{"input":"Android/R.attr.alpha"}]}"#).expect("sources");
    let [row] = plan.at("own").items() else {
        panic!("only reset")
    };
    assert_eq!(row.items()[1].number(), Some(1.));
    assert_eq!(plan.at("inherited").items().len(), 1);
}

#[test]
fn the_owner_and_element_select_the_value_with_its_property() {
    let tint = r#"{"input":"Android/R.attr.tint","index":1,"owner":"ImageView"}"#;
    let selected = read(Action::Write, tint).expect("tint mode");
    assert_eq!(
        selected.at("style").string("property"),
        Some("contentTintMode")
    );
    assert_eq!(
        selected.at("style").at("value").string("value"),
        Some("source-atop")
    );
    assert!(read(Action::Write, &tint.replace("ImageView", "unknown")).is_none());
    let row = r#"{"input":"Flutter/rendering.RenderRotatedBox.quarterTurns","value":2,"element":{"siblings":{}}}"#;
    let shape = read(Action::Write, row).expect("rotation");
    assert_eq!(
        shape.at("style").string("property"),
        Some("layoutQuarterTurns")
    );
    assert!(read(Action::Write, &row.replace("2,", "0.5,")).is_none());
}

#[test]
fn nested_feature_constants_preserve_integer_tokens() {
    let input = r#"{"input":"iOS/SwiftUICore.View.monospacedDigit()","index":0}"#;
    let pair = read(Action::Write, input).expect("tabular digits");
    let style = pair.at("style");
    assert_eq!(style.string("property"), Some("fontFeatures"));
    let [feature] = style.at("value").at("settings").items() else {
        panic!("single setting")
    };
    assert_eq!(feature.string("tag"), Some("tnum"));
    assert_eq!(feature.at("value").number(), Some(1.0));
}

#[test]
fn combination_fields_and_keyword_sets_follow_declaration_order() {
    fn check(input: &str, property: &str, source: (&str, F), args: &str, expected: &str) {
        let writes = catalog::lookup(input)
            .and_then(|rule| rule.writes.as_deref())
            .expect("compound declaration");
        // The host sends the index in the full list, even for sparse SDK arguments.
        let (key, binding) = source;
        let mut matches = writes.iter().enumerate().filter(|(_, write)| {
            write.string("property") == Some(property) && write.field(key) == Some(&binding)
        });
        let (index, _) = matches
            .next()
            .unwrap_or_else(|| panic!("missing {input} -> {property}"));
        assert!(matches.next().is_none(), "ambiguous {input} -> {property}");
        let mut request: F = serde_json::from_str(args).expect("arguments");
        request.put("input", text(input));
        request.put("index", position(index).expect("write index"));
        let reply = Action::Write.read(&request).expect("text declaration");
        let style = reply.at("style");
        assert_eq!(style.string("property"), Some(property), "{input}");
        assert_eq!(style.at("value").string("kind"), Some("keyword"), "{input}");
        assert_eq!(style.at("value").string("value"), Some(expected), "{input}");
    }

    let fields = F::object([
        ("start", text("applyHeightToFirstAscent")),
        ("end", text("applyHeightToLastDescent")),
    ]);
    check(
        "Flutter/widgets.Text.textHeightBehavior",
        "textBoxTrim",
        ("fields", fields),
        r#"{"element":{"siblings":{}},"value":{"end":{"value":true},"start":{"value":false}}}"#,
        "start",
    );
    for input in [
        "Flutter/widgets.Text.style",
        "Flutter/widgets.DefaultTextStyle.style",
    ] {
        check(
            input,
            "textDecorationLine",
            ("field", text("decoration")),
            r#"{"value":["lineThrough","underline"]}"#,
            "underline line-through",
        );
    }
}

#[test]
fn a_failed_origin_does_not_revert_either_axis_to_its_default() {
    let plan = read(
        Action::Rejected,
        r#"{"input":"Qt/Item.transformOrigin","reason":"unknown pivot","text":"origin"}"#,
    )
    .expect("failure");
    let [gap, x, y] = plan.items() else {
        panic!("one diagnostic and two placeholders")
    };
    assert_eq!(
        gap.at("unresolvedStyle").string("reason"),
        Some("unknown pivot")
    );
    for (row, name) in [(x, "transformOriginX"), (y, "transformOriginY")] {
        assert_eq!(row.at("placeholder"), &F::Bool(true));
        assert_eq!(row.at("style").string("property"), Some(name));
        let value = row.at("style").at("value");
        assert_eq!(value.string("kind"), Some("unresolved"));
        assert_eq!(value.string("text"), Some("origin"));
        assert_eq!(value.string("reason"), Some("unknown pivot"));
    }
}

#[test]
fn partial_writes_keep_property_order_and_report_each_reason_once() {
    let plan = read(
        Action::Rejected,
        r#"{"input":"grid","text":"grid()","missing":[
        {"property":"columnGap","reason":"unknown spacing"},
        {"property":"rowGap","reason":"unknown height"},
        {"property":"columnGap","reason":"unknown spacing"}]}"#,
    )
    .expect("partial");
    let [first, second, third, gap] = plan.items() else {
        panic!("ordered writes and diagnostic")
    };
    assert_eq!(first, third);
    assert_eq!(
        second.at("style").at("value").string("reason"),
        Some("unknown height")
    );
    assert_eq!(
        gap.at("properties").items(),
        &[text("columnGap"), text("rowGap"), text("columnGap")]
    );
    assert_eq!(
        gap.at("unresolvedStyle").string("reason"),
        Some("unknown spacing. unknown height")
    );
}

#[test]
fn inventory_keeps_the_model_value_with_its_property() {
    let rows = read(
        Action::Properties,
        r#""Android/R.attr.childIndicatorStart""#,
    )
    .expect("inventory");
    let [position, left, right] = rows.items() else {
        panic!("position and both sides")
    };
    assert_eq!(position.string("property"), Some("position"));
    assert_eq!(position.at("constant").string("kind"), Some("keyword"));
    assert_eq!(position.at("constant").string("value"), Some("absolute"));
    assert!(!left.has("constant") && !right.has("constant"));
}
