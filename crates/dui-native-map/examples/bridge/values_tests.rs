//! What the rules rely on when a fact is missing, null or an unusual number.
use super::*;
use serde_json::json;

fn field(name: &str, value: Value) -> Value {
    Value::Record(Shared::new(vec![(name.into(), value)]))
}

#[test]
fn unusual_values_keep_their_meaning() {
    let number = Value::Number;
    let word = |text: &str| Value::Text(text.into());
    let empty = || Value::list(Vec::new());
    // value, counts as yes, equals itself, as a number, as a text, as JSON
    let table = [
        (
            Value::Missing,
            false,
            true,
            f64::NAN,
            "undefined",
            json!(null),
        ),
        (Value::Null, false, true, 0., "null", json!(null)),
        (Value::Bool(true), true, true, 1., "true", json!(true)),
        (Value::Bool(false), false, true, 0., "false", json!(false)),
        (number(0.), false, true, 0., "0", json!(0)),
        (number(-0.), false, true, -0., "0", json!(0)),
        (number(f64::NAN), false, false, f64::NAN, "NaN", json!(null)),
        (
            number(f64::INFINITY),
            true,
            true,
            f64::INFINITY,
            "Infinity",
            json!(null),
        ),
        (number(0.5), true, true, 0.5, "0.5", json!(0.5)),
        (
            Value::Instant(0.),
            true,
            true,
            0.,
            "1970-01-01T00:00:00.000Z",
            json!("1970-01-01T00:00:00.000Z"),
        ),
        (
            Value::Instant(f64::NAN),
            true,
            false,
            f64::NAN,
            "Invalid Date",
            json!(null),
        ),
        (
            Value::Operation(Operation::recorded(Ok(Value::Null))),
            true,
            true,
            f64::NAN,
            "[operation]",
            json!(null),
        ),
        (word(""), false, true, 0., "", json!("")),
        (word(" -1.5 "), true, true, -1.5, " -1.5 ", json!(" -1.5 ")),
        (
            word("-Infinity"),
            true,
            true,
            f64::NEG_INFINITY,
            "-Infinity",
            json!("-Infinity"),
        ),
        (word("inf"), true, true, f64::NAN, "inf", json!("inf")),
        (word("4px"), true, true, f64::NAN, "4px", json!("4px")),
        (empty(), true, true, 0., "", json!([])),
        (
            field("a", number(1.)),
            true,
            true,
            f64::NAN,
            "[object Object]",
            json!({"a":1}),
        ),
    ];
    for (given, yes, same, as_a_number, as_a_text, as_json) in table {
        scope(std::slice::from_ref(&given), |args| {
            let v = args[0];
            assert_eq!(truth(v), yes, "{as_a_text}: yes");
            assert_eq!(equal(v, v), same, "{as_a_text}: same");
            let read = as_number(v);
            assert!(
                read.to_bits() == as_a_number.to_bits() || read.is_nan() && as_a_number.is_nan(),
                "{as_a_text}: {read}"
            );
            assert_eq!(string_value(v), as_a_text);
            assert_eq!(given.json(), as_json, "{as_a_text}: JSON");
        })
    }
}

#[test]
fn missing_null_and_zero_are_told_apart() {
    scope(
        &[Value::Null, Value::Number(0.), Value::Number(-0.)],
        |args| {
            let (none, zero, negative) = (args[0], args[1], args[2]);
            assert!(!equal(NONE, none) && !equal(none, zero) && !equal(NONE, zero));
            assert!(null(none) && !null(NONE));
            assert!(equal(zero, negative));
        },
    );
    let given = field("a", Value::Missing);
    scope(std::slice::from_ref(&given), |args| {
        // A member that is there but missing is a key. JSON leaves it out.
        assert_eq!(length(keys(args[0])), 1);
        assert!(args[0].field("a") == NONE && args[0].field("b") == NONE);
    });
    assert_eq!(given.json(), json!({}));
    assert_eq!(Value::list(vec![Value::Missing]).json(), json!([null]));
}

#[test]
fn lists_and_records_are_equal_only_to_themselves() {
    let one = Value::of(&json!({"a":[1]}));
    scope(&[one.clone(), one, Value::of(&json!({"a":[1]}))], |args| {
        assert!(equal(args[0], args[1]) && !equal(args[0], args[2]));
        assert!(equal(args[0].field("a"), args[1].field("a")));
        assert!(!equal(args[0].field("a"), args[2].field("a")));
        // Every holder sees a write.
        append(args[0].field("a"), text("new"));
        assert!(equal(at(args[1].field("a"), 1), text("new")));
        assert_eq!(length(args[2].field("a")), 1);
    })
}

#[test]
fn a_write_during_a_walk_has_a_defined_result() {
    scope(
        &[Value::of(&json!([1, 2])), Value::of(&json!({"a":1}))],
        |args| {
            let mut seen = 0;
            for place in 0..length(args[0]) {
                append(args[0], at(args[0], place));
                seen += 1;
            }
            assert_eq!((seen, length(args[0])), (2, 4));
            let names = keys(args[1]);
            for place in 0..length(names) {
                set(args[1], text("b"), at(names, place));
            }
            assert_eq!((length(names), length(keys(args[1]))), (1, 2));
            // A list may hold what was read from it, and a write into no record does nothing.
            set(NONE, text("a"), NONE);
            append(args[1], NONE);
            assert_eq!(length(args[1]), 0);
        },
    )
}

#[test]
fn names_keep_their_order_and_places_come_first() {
    let given = Value::of(&json!({}));
    scope(std::slice::from_ref(&given), |args| {
        for name in ["b", "10", "a", "2", "01", "-1", "b"] {
            set(args[0], text(name), text(name))
        }
        let names = value(keys(args[0])).json();
        assert_eq!(names, json!(["2", "10", "b", "a", "01", "-1"]));
    });
}

#[test]
fn a_run_leaves_nothing_behind() {
    let before = LIVING.get();
    let result = scope(&[Value::of(&json!([{"a":1}]))], |args| {
        let inner = scope(&[Value::Null], |args| null(args[0]));
        assert!(inner && is_array(args[0]));
        value(object([("kept", at(args[0], 0)), ("other", array())]))
    });
    assert_eq!(result.json(), json!({"kept":{"a":1},"other":[]}));
    assert_eq!(LIVING.get(), before + 3);
    drop(result);
    assert_eq!(LIVING.get(), before);
    let failed = std::panic::catch_unwind(|| scope(&[Value::Null], |_| panic!("stopped")));
    assert!(failed.is_err());
    assert_eq!((LIVING.get(), value(Js(1)).json()), (before, json!(null)));
}

#[test]
fn parts_of_a_text_count_as_the_host_counts() {
    scope(&[Value::Text("a\u{1f600}é".into())], |args| {
        assert_eq!(as_number(args[0].field("length")), 4.);
        assert_eq!(string_value(slice(args[0], 3., f64::INFINITY)), "é");
        assert_eq!(string_value(slice(args[0], 0., 1.)), "a");
        assert_eq!(string_value(slice(args[0], 9., 12.)), "");
    });
    scope(&[Value::of(&json!([[1, [2]], 3]))], |args| {
        assert_eq!(value(slice(args[0], 1., f64::INFINITY)).json(), json!([3]));
        assert_eq!(value(flat_one(args[0])).json(), json!([1, [2], 3]));
        assert!(!includes(args[0], numeric(1.)) && includes(args[0], numeric(3.)));
        assert!(includes(list(&[numeric(f64::NAN)]), numeric(f64::NAN)));
    });
}
