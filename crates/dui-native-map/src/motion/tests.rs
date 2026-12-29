use super::*;

fn input(s: &str) -> F {
    serde_json::from_str(s).expect("test input")
}

#[test]
fn platform_names_and_prefixes_preserve_overrides() {
    let constant = rule(
        "Compose",
        "curves",
        "androidx.compose.animation.core.FastOutSlowInEasing",
    )
    .expect("table");
    assert_eq!(
        constant,
        rule("compose", "curves", "FastOutSlowInEasing").expect("short name")
    );
    assert!(constant.is_some());
    let forever = rule("iOS", "timings", "repeatForever")
        .expect("table")
        .expect("repeat rule");
    assert_eq!(forever.at("defaults").string("count"), Some("infinite"));
    assert_eq!(forever.at("defaults").at("autoreverses"), &F::Bool(true));
    assert!(
        rule("iOS", "curves", "constructor")
            .expect("table")
            .is_none()
    )
}

#[test]
fn a_partial_spring_form_keeps_only_unrelated_defaults() {
    let rule = input(
        r#"{"kind":"spring","duration":"seconds","stiffness":"k","forms":[{"when":["k"],"defaults":{"mass":1}}],"defaults":{"seconds":1,"delay":2}}"#,
    );
    let values = arguments::resolve(&rule, &input(r#"{"k":80}"#)).expect("spring form");
    assert_eq!(values, input(r#"{"mass":1,"delay":2,"k":80}"#))
}

#[test]
fn path_subdivision_is_bounded_and_preserves_the_endpoint() {
    let line = input("[[1,1]]");
    let result = points::approximate(&line, 0.002).expect("line");
    assert_eq!(result.at("points").items().len(), 2);
    let curve = input("[[0.25,0.8,0.75,0.2,1,1]]");
    assert!(
        points::approximate(&curve, 0.002)
            .expect("s-curve")
            .at("points")
            .items()
            .len()
            > 2
    );
    assert!(points::approximate(&curve, 1e-24).is_err());
    assert!(points::approximate(&curve, 0.).is_err());
    assert!(points::approximate(&input("[[1]]"), 0.002).is_err())
}

#[test]
fn a_repeat_is_one_clock_even_with_a_large_count() {
    let value = input(r#"{"timing":{"delayMs":20,"durationMs":80},"count":4294967295}"#);
    let result = Action::Repeat.read(&value).expect("clock");
    assert_eq!(result.at("easing").at("start").number(), Some(0.2));
    assert_eq!(result.at("iterations"), value.at("count"));
    assert!(!result.has("delayMs"))
}

#[test]
fn recorded_curve_fields_and_diagnostics_stay_in_source_order() {
    // JS numbers do not retain whether a source literal was 1 or 1.0.
    // Preserve every numeric value and the original record field order.
    fn js_numbers(v: &mut F) {
        match v {
            F::Number(n) => n.whole = n.value.fract() == 0.,
            F::List(values) => values.iter_mut().for_each(js_numbers),
            F::Record(fields) => fields.iter_mut().for_each(|(_, value)| js_numbers(value)),
            F::Null | F::Bool(_) | F::Text(_) => {}
        }
    }
    for line in include_str!("../../tests/motion_curves.jsonl").lines() {
        let row = input(line);
        let [_, args, expected] = row.items() else {
            panic!("invalid case {line}")
        };
        let [platform, spec] = args.items() else {
            panic!("missing curve {line}")
        };
        let actual = curves::read(platform.text().expect("platform"), spec, 0);
        if let Some(reason) = expected.string("gap") {
            assert_eq!(actual.expect_err("gap"), reason, "{line}");
        } else {
            let mut curve = actual.expect("curve");
            js_numbers(&mut curve);
            assert_eq!(curve, *expected.at("result"), "{line}");
        }
    }
}
