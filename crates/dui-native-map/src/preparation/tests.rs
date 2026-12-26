use super::*;

fn read(action: Action, src: &str) -> Option<F> {
    action.read(&serde_json::from_str(src).expect("preparation fixture"))
}

#[test]
fn empty_and_missing_selection_are_distinct() {
    let empty = read(
        Action::FormatFacts,
        r#"{"value":{"type":"Descriptor","arguments":{"fonts":[]}}}"#,
    )
    .expect("no buttons");
    assert_eq!(empty.at("numbers"), &F::object([]));
    assert_eq!(
        read(
            Action::FormatFacts,
            r#"{"value":{"type":"Descriptor","arguments":{"textAlignments":["other"]}}}"#
        ),
        None
    );
}

#[test]
fn clock_uses_other_format_only_for_explicit_null() {
    let input = r#"{"args":{"t":0,"long":true,"a":"h","b":null},"rule":{"time":"t","is24Hour":"long","twelve":"a","twentyFour":"b"},"valid":true}"#;
    assert_eq!(
        read(Action::Clock, input).expect("null").string("format"),
        Some("h")
    );
    assert!(
        !read(Action::Clock, &input.replace(",\"b\":null", ""))
            .expect("absent")
            .has("format")
    );
}

#[test]
fn unresolved_values_do_not_get_substitutes() {
    assert_eq!(
        read(
            Action::Pieces,
            r#"{"items":["a",{"type":"Writer","written":true}]}"#
        ),
        None
    );
    assert_eq!(
        read(
            Action::Allowed,
            r#"{"years":true,"answers":{"years":{"2026":null}}}"#
        ),
        None
    );
    assert_eq!(
        read(Action::StepTicks, r#"{"range":[0,1],"step":0.3}"#),
        None
    );
    let result = read(Action::Container, "{}").expect("missing container");
    assert_eq!(
        result.string("reason"),
        Some("The shape depends on the environment: containerShape")
    );
}

#[test]
fn later_point_size_removes_style_weight_but_not_explicit_weight() {
    let input = r#"{"self":true,"args":{"self":{"value":{"styleWeight":{},"ownWeight":{}}},"pointSize":{"value":14}}}"#;
    let answer = read(Action::Symbol, input).expect("symbol");
    assert!(!answer.has("styleWeight"));
    assert_eq!(answer.at("weight").string("member"), Some("ownWeight"));
}

#[test]
fn locale_uses_script_first_and_respects_supported_order() {
    let answer = read(
        Action::Language,
        r#"{"wanted":"zh_Hant_CN","supported":["zh_CN","zh_Hant_TW","zh_Hant_HK"]}"#,
    )
    .expect("locale");
    assert_eq!(answer.string("locale"), Some("zh_Hant_TW"));
}

#[test]
fn a_capsule_with_an_unresolved_argument_has_no_default_radius() {
    assert_eq!(read(Action::Capsule, r#"{"maximumRadius":{}}"#), None);
    for input in ["{}", r#"{"maximumRadius":{"value":null}}"#] {
        let shape = read(Action::Capsule, input).expect("optional maximum");
        assert_eq!(
            shape.at("value").at("cornerRadius").at("value"),
            &num(9999.)
        );
    }
}
