//! Prepared content keeps live widgets and leaves incomplete values unresolved.
use super::*;

fn fresh() -> V {
    json!({"children":[],"numbers":{},"slots":{},"unresolved":[],"uncalled":[]})
}
fn node(kind: &str, given: V) -> V {
    json!({"type":kind,"arguments":given})
}
fn action(name: &str, args: V) -> V {
    call(&format!("content-actions.ACTIONS.{name}"), args)
}

#[test]
fn clock_fields_keep_quoted_letters_and_require_the_zone_name_only_outside_quotes() {
    let date = json!({"$date":"2024-02-29T00:09:05Z"});
    let formatted = |pattern: &str| call("calendar-host.formatted", json!([pattern, date]));
    let rules = json!({"Timer":{"writes":"elapsed","elapsed":"seconds","format":"label"}});
    let timer = node(
        "Timer",
        json!({"seconds":-3601.25,"label":"At %s %s","keep":true}),
    );
    let rows = run(vec![
        formatted("yy 'z' HH:mm:ss '' h"),
        formatted("hh:mm z"),
        call("calendar-host.withClockText", json!([rules, timer])),
    ]);
    assert_eq!(value(&rows[0]), "24 z 00:09:05 ' 12");
    assert_eq!(value(&rows[1]), &undefined());
    assert_eq!(
        value(&rows[2])["arguments"],
        json!({"keep":true,"text":"At −1:00:01 %s"})
    );
}

#[test]
fn output_pieces_retain_inline_widget_identity_and_fail_before_a_partial_write() {
    let mut found = fresh();
    found["children"] = json!(["a"]);
    let writer = |output: V| node("Writer", json!({"output":output}));
    let rows = run(vec![
        hold(
            "view",
            node("Image", json!({"callback":{"$callback":"unread"}})),
        ),
        hold("found", found),
        action(
            "pieces",
            json!([
                reference("found"),
                ["b", writer(json!("c")), reference("view"), "d"]
            ]),
        ),
        same(reference("found.children.1"), reference("view")),
        action(
            "pieces",
            json!([reference("found"), ["x", writer(V::Null)]]),
        ),
        show(reference("found.children")),
    ]);
    value(&rows[2]);
    assert_eq!(rows[3], true);
    assert_eq!(value(&rows[4]), false);
    let view = node("Image", json!({"callback":{"$function":true}}));
    assert_eq!(rows[5], json!(["abc", view, "d"]));
}

#[test]
fn a_step_without_callback_results_keeps_both_reasons_and_its_original_content() {
    let rows = run(vec![
        hold("found", fresh()),
        hold("content", node("View", json!({"text":"a"}))),
        action(
            "steps",
            json!([reference("found"), [node("Step", json!({"content":reference("content")}))],
                {"given":ordered(r#"{"stepIconBuilder":"icon","controlsBuilder":"controls"}"#)}]),
        ),
        show(reference("found")),
        same(
            reference("found.slots.content.0.arguments.content"),
            reference("content"),
        ),
    ]);
    value(&rows[2]);
    let found = &rows[3];
    assert_eq!(
        found["unresolved"],
        json!(["stepIconBuilder", "controlsBuilder"])
    );
    assert_eq!(found["uncalled"], found["unresolved"]);
    assert_eq!(rows[4], true);
}

#[test]
fn uneven_ticks_and_incomplete_corner_sizes_remain_unresolved() {
    let ticks: V = [json!(0), json!(0.4), json!(1)]
        .iter()
        .map(|n| node("Tick", json!({"n":n})))
        .collect();
    let corners = json!({"topLeading":{"width":3},"bottomLeading":{"width":7}});
    let rows = run(vec![
        hold("found", fresh()),
        action(
            "evenTicks",
            json!([reference("found"), ticks,
                {"rule":{"at":"n","evenTicks":"marks","within":"range"},"given":{}}]),
        ),
        show(reference("found.numbers")),
        call("native-values.clearOf", json!([corners])),
        call("native-values.clearOf", json!([corners, "horizontal"])),
    ]);
    assert_eq!(value(&rows[1]), false);
    assert_eq!(rows[2], json!({}));
    assert_eq!(value(&rows[3]), &undefined());
    assert_eq!(
        value(&rows[4]),
        &json!({"top":0,"leading":7,"bottom":0,"trailing":0})
    );
}

#[test]
fn supported_script_precedes_a_region_match_and_invalid_locales_remain_arguments() {
    let rules = json!({"holders":{"App":{"locale":"locale","supported":"supported"}}});
    let app = |locale: &str| {
        let app = node(
            "App",
            json!({"locale":locale,"supported":["zh_CN","zh_Hant_TW"]}),
        );
        call("local-words.withLanguage", json!([app, {}, rules]))
    };
    let rows = run(vec![app("zh_Hant_CN"), app("invalid")]);
    assert_eq!(value(&rows[0])["environment"]["locale"], "zh_Hant_TW");
    assert_eq!(value(&rows[1])["arguments"]["locale"], "invalid");
}

#[test]
fn only_an_explicit_null_descriptor_leaves_the_formatting_buttons_alone() {
    let mut steps = vec![hold("found", fresh())];
    for descriptor in [
        V::Null,
        undefined(),
        number("NaN"),
        number("Infinity"),
        number("-Infinity"),
    ] {
        steps.push(action(
            "formatFacts",
            json!([reference("found"), descriptor]),
        ));
    }
    steps.push(show(reference("found")));
    let rows = run(steps);
    assert_eq!(value(&rows[1]), &undefined());
    for row in &rows[2..6] {
        assert_eq!(value(row), false);
    }
    assert_eq!(rows[6], fresh());
}
