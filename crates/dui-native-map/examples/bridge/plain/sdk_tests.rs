//! The SDK values on plain values against their recordings.
use super::*;
use dui_native_map::FactValue as F;

fn ask(name: &str, args: &[Value]) -> Value {
    content_operation(name, args).unwrap_or_else(|failed| panic!("{name}: {failed}"))
}
fn json(text: &str) -> Value {
    let fact: F = serde_json::from_str(text).expect("a recorded value");
    scope(&[], |_| value(facts::live(&fact)))
}
fn done(made: Outcome) -> Js {
    made.unwrap_or_else(|failed| panic!("{}", string_value(failed)))
}
/// The JSON as the recordings have it, with the members in their order.
fn told(v: &Value) -> String {
    scope(std::slice::from_ref(v), |v| {
        string_value(done(builtins::serialize(v[0])))
    })
}

#[test]
fn a_value_keeps_its_type_and_problem_by_reference() {
    let given = json(r#"[{"platform":"iOS","value":{"api":"UIKit.UIColor.brown"}}]"#);
    let color = part(&ask("sdk.resolve", &[given]), "0.value");
    let tags = |v: &Value| told(&ask("sdk.tags", std::slice::from_ref(v)));
    assert_eq!(tags(&color), r#"[[[],"color",null]]"#);
    // Every holder has the same value, and so its type.
    let held = record([("color", &color)]);
    assert!(same(&part(&held, "color"), &color));
    assert_eq!(tags(&part(&held, "color")), r#"[[[],"color",null]]"#);
    // The shipped crate reads a request with it and gives the same value back.
    let row = json(r#"[{"platform":"iOS","path":"UIKit.UILabel.textColor"}]"#);
    put(&part(&row, "0"), "value", &color);
    let back = scope(&[row], |row| {
        let request = object([
            (
                "reader",
                object([("op", text("resolve")), ("theme", fresh())]),
            ),
            ("value", row[0]),
        ]);
        value(done(builtins::exchange(list(&[request]), false)))
    });
    assert!(same(&part(&back, "0.0.value"), &color), "{}", told(&back));
    // Equal content is another value, without the type.
    let copy = scope(std::slice::from_ref(&color), |v| {
        value(done(builtins::cloned(v[0])))
    });
    assert_eq!(told(&copy), told(&color));
    assert_eq!(tags(&copy), "[]");
    let unread = part(&ask("readers.problem", &[json(r#""unmeasured""#)]), "value");
    assert_eq!(tags(&unread), r#"[[[],null,"unmeasured"]]"#);
}

#[test]
fn recorded_recipes_give_the_same_values_types_and_reasons() {
    let rows = include_str!("../../../tests/sdk_recipes.jsonl").lines();
    let mut count = 0;
    for (at, row) in rows.enumerate() {
        let row = json(row);
        let facts = scope(&[part(&row, "0")], |fact| value(list(fact)));
        let made = part(&ask("sdk.resolve", &[facts]), "0");
        let read = part(&made, "value");
        let tags = ask("sdk.tags", std::slice::from_ref(&read));
        let made = scope(&[read, part(&made, "unit"), tags], |made| value(list(made)));
        assert_eq!(told(&made), told(&part(&row, "1")), "recipe {}", at + 1);
        count += 1;
    }
    assert_eq!(count, 64);
}

#[test]
fn a_text_becomes_a_number_as_in_node() {
    let number = |v: &str| {
        let made = ask_number(&json(v));
        made.is_finite().then_some(made)
    };
    for (given, want) in [
        (r#"" \ufeff0.50\ufeff""#, Some(0.5)),
        (r#"["0b11"]"#, Some(3.)),
        (r#"[["0o17"]]"#, Some(15.)),
        (r#""0XfF""#, Some(255.)),
        (r#""""#, Some(0.)),
        (r#""\u00850\u0085""#, None),
        (r#""0x""#, None),
        (r#""-0x1""#, None),
        (r#""0b2""#, None),
        (r#""1px""#, None),
        (r#"["1","2"]"#, None),
    ] {
        assert_eq!(number(given), want, "{given}");
    }
}
fn ask_number(v: &Value) -> f64 {
    scope(std::slice::from_ref(v), |v| as_number(v[0]))
}
