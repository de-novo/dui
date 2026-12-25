//! The style that an app gives the days of a calendar. Each day is one part of the model, by its
//! own state: no day is left out, and none is two of them.

use super::*;

const DAYS: [&str; 6] = [
    "day",
    "chosen-day",
    "closed-day",
    "today",
    "chosen-today",
    "range-day",
];

/// A color for each of these parts, told from the others by its last digits.
fn dressed(names: &[&str]) -> Value {
    let one = |(at, name): (usize, &&str)| {
        json!({ "part": name, "style": [{ "property": "color",
            "value": { "kind": "color", "value": format!("#ab{at:04}") },
            "from": { "syntax": "inline", "text": "app", "location": location() } }] })
    };
    names.iter().enumerate().map(one).collect()
}

/// The boxes with exactly this name, which `named` also finds in a longer one.
fn boxes<'a>(element: &'a Element, name: &str) -> Vec<&'a Element> {
    let mut found = Vec::new();
    named(element, name.rsplit('-').next().unwrap_or(name), &mut found);
    found.retain(|one| {
        let own = one.id.rsplit('/').next().unwrap_or_default();
        own.split_once('-').is_some_and(|(_, own)| own == name)
    });
    found
}

/// The part that gives each box with this name its color.
fn told(control: Value, name: &str, names: &[&str]) -> Vec<String> {
    let mut control = control;
    control["parts"] = dressed(names);
    let model = drawn(control, &[]);
    let part_of = |element: &&Element| {
        let style = element.style.iter();
        let app = style.filter_map(|one| match &one.value {
            V::Color { value, .. } if one.property == P::Color => value.strip_prefix("#ab"),
            _ => None,
        });
        let all: Vec<&str> = app
            .filter_map(|at| names.get(at.parse::<usize>().ok()?).copied())
            .collect();
        all.join("+")
    };
    boxes(root(&model), name).iter().map(part_of).collect()
}

/// The days that are something else than a plain `day`, as `14 chosen-day`.
fn special(days: &[String]) -> Vec<String> {
    let other = days.iter().enumerate().filter(|(_, name)| *name != "day");
    other
        .map(|(at, name)| format!("{} {name}", at + 1))
        .collect()
}

#[test]
fn every_day_of_a_month_is_one_part() {
    let month = |look: &str, numbers: Value| {
        let kind = if look == "flutter" && numbers["range-end"].is_null() {
            "calendar"
        } else {
            "date-picker"
        };
        let mut control = json!({ "kind": kind, "look": look, "numbers": numbers });
        if !control["numbers"]["range-end"].is_null() {
            control["variant"] = json!("range");
        }
        let days = told(control, "number", &DAYS);
        assert_eq!(days.len(), 31, "{look}");
        special(&days)
    };
    for look in ["flutter", "compose"] {
        let mut numbers = json!({ "days": 31, "firstWeekday": 3, "index": 13, "today": 15 });
        assert_eq!(month(look, numbers.clone()), ["14 chosen-day", "16 today"]);
        numbers["today"] = json!(13);
        assert_eq!(month(look, numbers.clone()), ["14 chosen-today"]);
        numbers["range-end"] = json!(16);
        assert_eq!(
            month(look, numbers),
            [
                "14 chosen-today",
                "15 range-day",
                "16 range-day",
                "17 chosen-day"
            ]
        );
    }
    let mut closed = json!({ "days": 31, "firstWeekday": 3, "index": 13, "today": 15 });
    closed["first-enabled"] = json!(2);
    closed["last-enabled"] = json!(29);
    assert_eq!(
        month("flutter", closed),
        [
            "1 closed-day",
            "2 closed-day",
            "14 chosen-day",
            "16 today",
            "31 closed-day"
        ]
    );
}

/// The second month of a range is asked for its own days, not for those of the first one.
#[test]
fn the_months_of_a_range_do_not_share_their_days() {
    let numbers = json!({ "days": 31, "firstWeekday": 3, "index": 29, "range-end": 33, "next-days": 30,
        "next-firstWeekday": 6, "next-index": -2, "next-range-end": 2 });
    let control =
        json!({ "kind": "date-picker", "look": "compose", "variant": "range", "numbers": numbers });
    let first = special(&told(control.clone(), "number", &DAYS));
    assert_eq!(first, ["30 chosen-day", "31 range-day"]);
    let second = special(&told(control, "next-number", &DAYS));
    assert_eq!(second, ["1 range-day", "2 range-day", "3 chosen-day"]);
}

#[test]
fn the_numbers_of_a_clock_are_told_apart() {
    let names = ["dial-number", "chosen-dial-number"];
    let count = |look: &str, more: Value, name: &str| {
        let mut control =
            json!({ "kind": "time-picker", "look": look, "numbers": { "hour": 12, "minute": 5 } });
        if !more.is_null() {
            control["variant"] = more;
        }
        let told = told(control, name, &names);
        let of = |part: &str| told.iter().filter(|one| *one == part).count();
        (of("dial-number"), of("chosen-dial-number"))
    };
    for variant in [Value::Null, json!("twenty-four")] {
        let all = if variant.is_null() { 11 } else { 23 };
        assert_eq!(count("flutter", variant.clone(), "number"), (all, 0));
        assert_eq!(count("flutter", variant, "chosen-number"), (0, 1));
    }
}

/// Android's view has no color of its own for today, and its inner hours have one.
#[test]
fn the_days_and_hours_of_android_are_one_part_each() {
    let numbers = json!({ "days": 31, "firstWeekday": 3, "index": 13, "today": 15,
        "first-enabled": 1, "last-enabled": 29 });
    for kind in ["calendar", "date-picker"] {
        let control = json!({ "kind": kind, "look": "android-views", "numbers": numbers });
        let days = told(control, "number", &DAYS);
        assert_eq!(days.len(), 31, "{kind}");
        assert_eq!(
            special(&days),
            ["1 closed-day", "14 chosen-day", "31 closed-day"]
        );
    }
    let names = [
        "dial-number",
        "chosen-dial-number",
        "inner-dial-number",
        "chosen-inner-dial-number",
    ];
    for (hour, outer, inner) in [(9, 1, 0), (21, 0, 1), (0, 0, 1)] {
        let control = json!({ "kind": "time-picker", "look": "android-views",
            "variant": "twenty-four", "numbers": { "hour": hour, "minute": 5 } });
        let count = |name: &str, part: &str| {
            let told = told(control.clone(), name, &names);
            assert!(told.iter().all(|one| one == part), "{name}: {told:?}");
            told.len()
        };
        assert_eq!(count("number", "dial-number"), 12 - outer);
        assert_eq!(count("chosen-number", "chosen-dial-number"), outer);
        assert_eq!(count("inner-number", "inner-dial-number"), 12 - inner);
        assert_eq!(
            count("inner-chosen-number", "chosen-inner-dial-number"),
            inner
        );
    }
}
