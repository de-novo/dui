use super::*;
fn read(action: Action, request: &str) -> Option<F> {
    action.read(&serde_json::from_str(request).expect("valid observation"))
}
#[test]
fn a_copy_keeps_unspecified_colors_but_a_fresh_theme_does_not() {
    let request = r##"{"platform":"flutter","kind":"ColorScheme.copyWith","args":{"primary":"#abcdef"},"around":{"scheme":"dark","colors":{"onSurface":"#123456"}}}"##;
    let palette = read(Action::Palette, request).expect("copy");
    assert_eq!(palette.string("scheme"), Some("dark"));
    assert_eq!(palette.at("colors").string("onSurface"), Some("#123456"));
    assert_eq!(palette.at("colors").string("primary"), Some("#abcdef"));
    let fresh = read(
        Action::Palette,
        &request.replace("ColorScheme.copyWith", "unknown"),
    )
    .expect("unread");
    assert!(fresh.at("colors").pairs().is_empty());
}
#[test]
fn appearance_falls_back_one_condition_at_a_time() {
    let plan = read(
        Action::Appearance,
        r#"["a",null,"b",null,"d",null,null,null]"#,
    )
    .expect("appearance");
    assert_eq!(plan.at("members").items()[7], F::numeric(4.));
    assert_eq!(
        plan.at("depends").items(),
        &[F::Bool(true), F::Bool(true), F::Bool(false)]
    );
    assert!(
        read(
            Action::Appearance,
            "[null,null,null,null,null,null,null,null]"
        )
        .is_none()
    );
}
#[test]
fn defaults_are_used_only_after_a_role_is_supplied() {
    let request = r#"{"write":{"fields":{"width":"a","height":"b"},"defaults":{"height":0}},"args":{"a":{"value":null}}}"#;
    assert_eq!(
        read(Action::Argument, request)
            .expect("omitted")
            .string("status"),
        Some("omit")
    );
    assert_eq!(
        read(Action::Argument, &request.replace("null", "0"))
            .expect("set")
            .at("roles")
            .string("width"),
        Some("a")
    );
    assert!(
        read(
            Action::Argument,
            &request.replace("null", "false").replace("\"height\":0", "")
        )
        .is_none()
    );
}
#[test]
fn an_unresolved_winner_does_not_leave_a_stale_declaration() {
    let rows = r#"[{"at":0,"property":"color","index":0,"value":"red"},{"at":1,"input":"tint","index":1,"blocked":[{"property":"color"}]}]"#;
    let plan = read(Action::Ordered, rows).expect("ordered");
    assert_eq!(plan.items()[2].string("stale"), Some("color"));
    let unordered = read(Action::Precedence, rows).expect("unordered");
    assert_eq!(
        unordered.items()[1].string("reason"),
        Some("An attribute that takes precedence for this property is unresolved")
    );
}
#[test]
fn a_shadow_after_transparency_requires_a_wrapper() {
    let items = r#"[{"index":0,"property":"opacity"},{"index":1,"input":"shadow","property":"filter","effect":true,"value":{"operations":[{"kind":"dropShadow"}]}}]"#;
    let out = read(Action::Modifiers, items).expect("plan");
    assert_eq!(
        out.items()[1].text(),
        Some("Its shadow falls from an already transparent view, which needs a wrapper node")
    );
}

#[test]
fn a_missing_selector_can_take_its_default_but_a_null_case_is_inert() {
    let v = r#"{"missing":true,"by":{"missing":"normal","cases":{"normal":{},"other":null}},"key":"unknown"}"#;
    assert_eq!(
        read(Action::Choose, v).expect("default").string("key"),
        Some("normal")
    );
    assert_eq!(
        read(Action::Choose, &v.replace("true", "false"))
            .expect("inert")
            .string("status"),
        Some("inert")
    );
}

#[test]
fn accepted_alternatives_and_substitutions_use_the_bound_limit() {
    let v = r#"{"rule":{"required":[["ink","brush"]],"substitute":[{"field":"mode","values":["fade"],"when":{"field":"lines","atLeast":2},"as":"cut"}]},"valid":true,"args":{"ink":{"value":null},"mode":{"value":"fade"},"lines":{"value":2}}}"#;
    let changed = read(Action::Arguments, v).expect("binding");
    assert_eq!(
        changed.at("changed").at("mode").string("value"),
        Some("cut")
    );
    assert!(read(Action::Arguments, &v.replace("\"ink\":", "\"other\":")).is_none());
    let absent = read(
        Action::Arguments,
        &v.replace("\"value\":2", "\"value\":null"),
    )
    .expect("binding");
    assert!(absent.at("changed").pairs().is_empty());
}

#[test]
fn empty_omitted_and_inert_writes_have_different_effects() {
    assert!(read(Action::Compound, r#"{"empty":true,"steps":[]}"#).is_none());
    for steps in [
        r#"[{"status":"omit"}]"#,
        r#"[{"effective":true,"status":"inert"}]"#,
    ] {
        let plan =
            read(Action::Compound, &format!(r#"{{"steps":{steps}}}"#)).expect("no visible effect");
        assert!(plan.at("kept").items().is_empty());
    }
    assert!(
        read(
            Action::Compound,
            r#"{"steps":[{"effective":true,"status":"omit"}]}"#
        )
        .is_none()
    );
}

#[test]
fn compound_ties_and_missing_reasons_keep_conversion_order() {
    let request = r#"{"steps":[{"property":"left"},{"property":"width","missing":"unknown"},{"property":"left"},{"property":"right"},{"property":"left","precedence":1}]}"#;
    let out = read(Action::Compound, request).expect("selection");
    assert_eq!(
        out.at("missing").items()[0].string("reason"),
        Some("unknown")
    );
    assert_eq!(
        out.at("ties").items(),
        &[F::List(vec![F::numeric(0.), F::numeric(1.)])]
    );
    assert_eq!(out.at("kept").items()[0].string("property"), Some("right"));
    assert_eq!(
        out.at("kept").items()[1].field("index"),
        Some(&F::numeric(3.))
    );
}

#[test]
fn incomplete_style_tables_report_missing_facts_instead_of_trapping_wasm() {
    for request in [
        r#"{"rule":{},"foreground":null,"prominence":"standard"}"#,
        r#"{"rule":{"prominent":[]},"foreground":null,"prominence":"increased"}"#,
        r#"{"rule":{"only":{"test":{"usual":[]}}},"name":"test"}"#,
    ] {
        let reply = read(Action::Family(appearance::Action::Role), request).expect("diagnostic");
        assert!(
            reply
                .string("error")
                .is_some_and(|s| s.contains("not given"))
        );
    }
}
