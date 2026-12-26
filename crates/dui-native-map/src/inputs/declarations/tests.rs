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
