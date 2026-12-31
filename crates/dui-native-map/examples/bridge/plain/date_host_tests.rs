//! What the date rules rely on where JSON cannot carry it: identity, operations of the
//! application, and the errors for what is not recorded.
use super::super::date as run;
use super::*;
use serde_json::{Value as Json, json};
use std::rc::Rc;

fn args(json: &Json) -> Vec<Value> {
    let items = json.as_array().expect("arguments").iter();
    items.map(marked).collect()
}
fn read(op: &str, json: &Json) -> Result<Json, String> {
    run(op, &args(json)).map(|made| made.json())
}
/// Put an operation into a record.
fn with(record: &Value, name: &str, operation: &Rc<Operation>) {
    scope(std::slice::from_ref(record), |args| {
        let operation = hold(Value::Operation(operation.clone()));
        set(args[0], text(name), operation)
    })
}
fn answers(word: &str) -> Rc<Operation> {
    Operation::recorded(Ok(Value::Text(word.into())))
}
fn fails() -> Rc<Operation> {
    Operation::recorded(Err("unexpected observation".into()))
}
fn calls(operation: &Operation) -> Vec<Json> {
    match operation {
        Operation::Recorded { calls, .. } => calls.take(),
        Operation::Around { .. }
        | Operation::Bound { .. }
        | Operation::ClassName { .. }
        | Operation::Logged(_)
        | Operation::Words { .. } => {
            panic!("no recorded operation")
        }
    }
}

#[test]
fn a_text_names_the_time_that_the_host_reads() {
    // Recorded with Node 26.13.1.
    for (given, time) in [
        ("2024-02-29", Some(1_709_164_800_000.)),
        ("2024-02-30", Some(1_709_251_200_000.)),
        ("2024", Some(1_704_067_200_000.)),
        ("2024-02", Some(1_706_745_600_000.)),
        ("+012345-01-02", Some(327_403_468_800_000.)),
        ("-000001-01-02", Some(-62_198_668_800_000.)),
        ("2024-01-01T24:00Z", Some(1_704_153_600_000.)),
        ("2024-01-01T10:20:30.5Z", Some(1_704_104_430_500.)),
        ("2024-01-01T10:20:30.98765Z", Some(1_704_104_430_987.)),
        ("2024-01-01T10:20+0530", Some(1_704_084_600_000.)),
        ("2024-01-01T10:20+05:30", Some(1_704_084_600_000.)),
        ("2024-13-01", None),
        ("2024-01-32", None),
        ("2024-01-01T24:01Z", None),
        ("2024-01-01T23:60Z", None),
        ("2024-01-01T10:20:61Z", None),
        ("2024-01-01T10:20-24:00", None),
        ("+275760-09-13T00:00:00.001Z", None),
        ("soon", None),
        ("", None),
    ] {
        let Value::Instant(read) = day(given) else {
            panic!("{given} is a date")
        };
        assert_eq!((!read.is_nan()).then_some(read), time, "{given}");
    }
    // The host reads these in ways of its own, some of them in the zone of the machine.
    for given in [
        "1/",
        "2024-1-5",
        "Jan 5 2024",
        "2024-01-01 10:20Z",
        "2024-01-01T1:20Z",
    ] {
        let error = read("dateOf", &json!([given])).expect_err(given);
        assert!(error.contains("is not in the ISO form"), "{error}");
    }
}

#[test]
fn parts_of_a_day_count_on_past_their_end() {
    // Recorded with Node 26.13.1.
    let not = f64::NAN;
    for (parts, time) in [
        (vec![24., 0.], -1_451_692_800_000.),
        (vec![99., 11., 31.], 946_598_400_000.),
        (vec![100., 0.], -59_011_459_200_000.),
        (vec![-1., 0.], -62_198_755_200_000.),
        (vec![2024., 13., 0.], 1_738_281_600_000.),
        (vec![2024., 1., 29.9, 1.5, 2., 3.], 1_709_168_523_000.),
        (vec![275_760., 8., 13.], 8.64e15),
        (vec![275_760., 8., 14.], not),
        (vec![-271_821., 3., 20.], -8.64e15),
        (vec![-271_821., 3., 1.], not),
        (vec![2024., 0., 1e10], not),
    ] {
        scope(&[], |_| {
            let made = utc(&parts).map(as_number).unwrap_or(f64::INFINITY);
            assert!(made == time || made.is_nan() && time.is_nan(), "{parts:?}");
        })
    }
}

#[test]
fn parts_and_decorations_keep_the_given_values() {
    let selected = Value::of(&json!([{"a":1}, 5]));
    let parts = run(
        "calendarParts",
        &[Value::Text("selected".into()), selected.clone()],
    );
    scope(&[parts.expect("parts"), selected], |args| {
        assert!(equal(args[0].field("selected"), at(args[1], 0)));
        assert_eq!(value(args[0].field("others")).json(), json!([5]));
    });
    let time = run(
        "calendarParts",
        &args(&json!(["time", {"arguments":{"minute":null}}])),
    );
    scope(&[time.expect("parts")], |args| {
        assert_eq!(value(keys(args[0])).json(), json!(["hour", "minute"]));
        assert_eq!(value(args[0]).json(), json!({"minute":0}));
    });
    let given = args(&json!([
        {"platform":"gtk","look":"adwaita","kind":"calendar"},
        {"selected":{"$date":"2024-02-03"},
         "decorations":[{"date":{"$date":"2024-02-03"},"decoration":{"a":1}}]}
    ]));
    let made = run("calendarFacts", &given).expect("facts");
    scope(&[made, given[1].clone()], |args| {
        let decoration = at(args[1].field("decorations"), 0).field("decoration");
        let shown = at(args[0].field("slots").field("decoration-3"), 0);
        assert!(equal(shown, decoration));
        let marked = args[0].field("numbers").field("decorated");
        assert_eq!(as_number(marked), 1.);
    });
}

#[test]
fn error_words_run_once_and_only_when_they_show() {
    let control = json!({"platform":"flutter","look":"flutter","kind":"date-picker"});
    let entered = |given: &str, errors: &[(&str, &Rc<Operation>)]| {
        let all = args(&json!([control, {
            "mode":"input","entered":[given],
            "first":{"$date":"2024-02-02"},"last":{"$date":"2024-02-09"}
        }]));
        let (words, named) = (Value::of(&json!({})), Value::of(&json!({})));
        for (name, operation) in errors {
            with(&named, name, operation)
        }
        scope(&[all[1].clone(), words, named], |args| {
            set(args[1], text("errors"), args[2]);
            set(args[0], text("words"), args[1]);
        });
        run("calendarFacts", &all)
    };
    let (format, outside, order) = (answers("Bad"), answers("Out"), fails());
    let words = [
        ("format", &format),
        ("outside", &outside),
        ("order", &order),
    ];
    assert!(matches!(entered("2/3/2024", &words), Ok(Value::Missing)));
    assert!(calls(&format).is_empty());
    let text_of = |made: Result<Value, String>| {
        made.expect("facts").json()["slots"]["supporting-text"].clone()
    };
    assert_eq!(text_of(entered("soon", &words)), json!(["Bad"]));
    assert_eq!(calls(&format), [json!([])]);
    assert_eq!(text_of(entered("3/3/2024", &words)), json!(["Out"]));
    assert_eq!(calls(&outside), [json!([])]);
    assert!(calls(&format).is_empty() && calls(&order).is_empty());
    let failed = entered("soon", &[("format", &fails())]).err();
    assert_eq!(failed.as_deref(), Some("unexpected observation"));
}

#[test]
fn a_year_is_written_by_the_given_operation() {
    let given = json!([
        {"columns":3,"least":3,"above":0},
        {"first":{"$date":"2020-01-01"},"last":{"$date":"2022-01-01"},"selected":{"$date":"2021-01-01"}}
    ]);
    let years = |written: Value| {
        let mut all = args(&given);
        all.push(written);
        run("yearsOf", &all).map(|made| made.json()["slots"]["years"].clone())
    };
    assert_eq!(years(Value::Missing), Ok(json!(["2020", "2021", "2022"])));
    let named = answers("then");
    assert_eq!(
        years(Value::Operation(named.clone())),
        Ok(json!(["then", "then", "then"]))
    );
    assert_eq!(calls(&named), [json!([2020]), json!([2021]), json!([2022])]);
    let failed = years(Value::Operation(fails()));
    assert_eq!(failed, Err("unexpected observation".into()));
    let failed = years(Value::Number(4.));
    assert_eq!(failed, Err("TypeError: 4 is not a function".into()));
}

#[test]
fn a_failure_names_what_is_not_known() {
    for (op, given, wanted) in [
        (
            "weekStartOf",
            json!(["bad_locale"]),
            "RangeError: Incorrect locale information provided",
        ),
        (
            "weekStartOf",
            json!(["tlh"]),
            "the region of tlh is not recorded",
        ),
        (
            "weekStartOf",
            json!([["de"]]),
            "de is not the tag of a language",
        ),
        (
            "dateOf",
            json!(["2024-01-01T00:00Z", "Mars"]),
            "the time zone Mars is not recorded",
        ),
        (
            "daysOf",
            json!([{"shown":"2024-01-01"}]),
            "2024-01-01 is not a date",
        ),
        ("daysOf", json!([{}]), "undefined is not a date"),
        (
            "later",
            json!([]),
            "later is no operation of the converters",
        ),
        (
            "wheelsOf",
            json!([{"day":{"rows":0,"digits":6e8}}, {"selected":{"$date":"2024-02-29"}}, "en-US"]),
            "RangeError: Invalid string length",
        ),
    ] {
        let error = read(op, &given).expect_err(wanted);
        assert!(error.contains(wanted), "{op}: {error}");
    }
    assert_eq!(read("weekStartOf", &json!(["de-DE"])), Ok(json!(1)));
    // A date that has no time is a value, and the fields of none are not a date.
    assert!(matches!(
        run("dateOf", &args(&json!(["soon"]))),
        Ok(Value::Missing)
    ));
    let fields = json!([{"year":{"$number":"NaN"}}]);
    assert!(matches!(run("dateOf", &args(&fields)), Ok(Value::Missing)));
}

#[test]
fn a_private_part_of_a_tag_changes_no_name() {
    let names = |tag: &str| read("weekdayNames", &json!([1, tag]));
    let german = Ok(json!(["M", "D", "M", "D", "F", "S", "S"]));
    assert_eq!(names("de-x-a0"), german);
    assert_eq!(names("de"), german);
    assert_eq!(
        names("en-US"),
        Ok(json!(["M", "T", "W", "T", "F", "S", "S"]))
    );
}

#[test]
fn numbers_have_the_digits_of_their_language() {
    let written = |tag: &str, least: Json, number: f64| {
        scope(&[Value::of(&least)], |args| {
            let made = counter(text(tag), args[0]);
            let made = made.and_then(|made| counted(made, numeric(number)));
            made.map(string_value).map_err(string_value)
        })
    };
    assert_eq!(written("en-US", json!(2), 5.).as_deref(), Ok("05"));
    assert_eq!(written("en-US", json!(1), 2026.).as_deref(), Ok("2026"));
    let nepali = written("ne-NP-u-ca-gregory-nu-deva", json!(2), 7.);
    assert_eq!(nepali.as_deref(), Ok("०७"));
    for (least, number) in [
        (json!(0), 1.),
        (json!(22), 1.),
        (json!(1), -1.),
        (json!(1), 0.5),
    ] {
        assert!(written("en-US", least, number).is_err());
    }
}
