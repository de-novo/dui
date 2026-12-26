use super::*;

fn read(action: &str, input: &str) -> F {
    let operation: Action = serde_json::from_str(action).expect("placement action");
    operation.read(&serde_json::from_str(input).expect("source observations"))
}

#[test]
fn every_sibling_declaration_keeps_the_layout_constraint() {
    let names = Action::RelativeNames.read(&F::Null);
    assert_eq!(names.items().len(), 13);
    for name in names.items() {
        let request = obj([
            ("direction", text("rtl")),
            ("facts", obj([])),
            (
                "rules",
                F::List(vec![obj([
                    ("name", name.clone()),
                    ("id", text("anchor")),
                    (
                        "margins",
                        obj(["left", "right", "start", "end", "top", "bottom"]
                            .map(|side| (side, n(3.)))),
                    ),
                ])]),
            ),
        ]);
        let scalar = Action::Relative.read(&request);
        let reply = Action::SiblingEdges.read(&request);
        let [pair] = reply.items() else {
            panic!("one sibling declaration for {name:?}")
        };
        assert_eq!(pair.string("property"), Some("edgeConstraint"));
        assert_eq!(pair.at("value").string("kind"), Some("keyword"));
        let line = scalar.text().expect("constraint");
        assert!(line.contains("#anchor."));
        assert_eq!(pair.at("value").at("value"), &text(format!("\"{line}\"")));
    }
}

#[test]
fn incomplete_siblings_cannot_supply_an_edge() {
    for rules in [
        r#"[]"#,
        r#"[{"name":"layout_alignTop","id":"other"}]"#,
        r#"[{"name":"layout_below","id":"other","margins":{}}]"#,
    ] {
        assert_eq!(
            read(
                r#""siblingEdges""#,
                &format!(r#"{{"rules":{rules},"facts":{{}}}}"#)
            ),
            F::Null
        );
    }
}

#[test]
fn frame_values_are_rounded_once_and_missing_dimensions_keep_their_reason() {
    let action = r#"{"gtk":"childRatio"}"#;
    for (input, value) in [
        (r#"{"own":1.2345678}"#, n(1.234568)),
        (r#"{"width":7,"height":3}"#, n(2.333333)),
        (r#"{"width":4,"height":0}"#, text("Infinity")),
        (r#"{"width":0,"height":0}"#, text("NaN")),
    ] {
        let pair = read(action, input);
        assert_eq!(pair.string("property"), Some("aspectRatio"));
        assert_eq!(pair.at("value").string("kind"), Some("number"));
        assert_eq!(pair.at("value").at("value"), &value);
    }
    assert_eq!(
        read(action, r#"{"width":8}"#).string("error"),
        Some("height is not one number")
    );
}
