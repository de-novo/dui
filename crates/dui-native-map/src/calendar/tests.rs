use super::*;

fn read(action: Action, source: &str) -> Option<F> {
    let value: F = serde_json::from_str(source).expect("fixture");
    action.read(&value)
}

#[test]
fn grid_preserves_epoch_zero_and_clips_the_end() {
    let grid=read(Action::Days,r#"{"start":0,"next":2678400000,"weekday":4,"weekStart":1,"selected":0,"today":0,"end":2678400000,"isFilled":true}"#).expect("grid");
    assert_eq!(n(&grid, "firstWeekday"), Some(3.));
    assert_eq!(n(&grid, "index"), Some(0.));
    assert_eq!(n(&grid, "today"), Some(0.));
    assert_eq!(n(&grid, "range-end"), Some(30.));
}

#[test]
fn unanswered_day_does_not_override_a_closed_year() {
    assert_eq!(
        read(
            Action::Closed,
            r#"{"year":"2000","keys":["2000-02-29"],"days":{}}"#
        ),
        None
    );
    let closed = read(
        Action::Closed,
        r#"{"year":"2000","years":{"2000":false},"keys":["2000-02-29"],"days":{}}"#,
    )
    .expect("closed");
    assert_eq!(n(&closed, "closed"), Some(0.));
}

#[test]
fn invalid_entry_and_range_are_distinct() {
    let result = read(Action::Entry, r#"{"first":0,"dates":[null,-1]}"#).expect("entry");
    assert_eq!(
        result.at("messages").items(),
        [text("format"), text("outside")]
    );
    assert_eq!(read(Action::Years, r#"{"first":1,"last":0}"#), None);
    assert_eq!(
        read(Action::Shown, r#"{"today":-1,"first":0}"#),
        Some(text("first"))
    );
}

#[test]
fn wheel_rows_use_half_open_intervals() {
    let result=read(Action::Wheels,r#"{"columns":{"minute":{"rows":1}},"hour":0,"minute":1,"midnight":0,"first":60000,"last":119999}"#).expect("rows");
    let numbers = result.at("numbers");
    assert_eq!(n(numbers, "minute-row"), Some(1.));
    assert_eq!(n(numbers, "minute-closed-end"), Some(0.));
    assert_eq!(n(numbers, "minute-closed-2"), Some(2.));
}

#[test]
fn unknown_modes_and_patterns_have_no_substitute() {
    assert_eq!(
        read(
            Action::Rule,
            r#"{"control":{"modes":{"date":{}}},"mode":["date","missing"]}"#
        ),
        None
    );
    assert_eq!(Action::Skeleton.read(&text("y-M-d")), None);
    assert_eq!(
        Action::Skeleton
            .read(&text("yMMMd"))
            .expect("pattern")
            .string("month"),
        Some("short")
    );
}

#[test]
fn presentation_keeps_selection_width_and_prefers_date_columns() {
    let plan=read(Action::Display,r#"{"rule":{"texts":{"name":{"isSelected":true,"unset":"empty"}},"wheels":{"columns":{}},"timer":{},"clock":{},"order":[]},"lengths":{"name":5},"localized":true,"hour":true,"seconds":true,"separator":"h"}"#).expect("display");
    assert_eq!(
        plan.at("parts").items(),
        [text("clock"), text("dateWheels"), text("timerWheels")]
    );
    assert_eq!(
        plan.at("header").at("selected").at("ranges").items(),
        [F::List(vec![num(0.), num(5.)])]
    );
    assert_eq!(n(plan.at("header").at("numbers"), "name-unset"), Some(1.));
    assert_eq!(n(plan.at("marks"), "wide-separator"), Some(1.));
}
#[test]
fn entered_time_failure_takes_precedence_over_selection() {
    let plan=read(Action::Display,r#"{"rule":{"entered":"time","fails":"invalid","texts":{"name":{"isSelected":true}}},"lengths":{"name":2},"entered":true,"empty":true}"#).expect("display");
    assert!(yes(&plan, "empty"));
    assert!(!plan.at("header").has("selected"));
    assert_eq!(plan.at("states").items(), [text("invalid")]);
}

#[test]
fn entered_days_keep_the_hosts_order_and_separators() {
    let parts:F=serde_json::from_str(r#"[{"type":"day"},{"type":"literal","value":". "},{"type":"month"},{"type":"literal","value":". "},{"type":"year"}]"#).expect("parts");
    let entered = |value| {
        Action::EnteredDate.read(&F::object([
            ("text", text(value)),
            ("parts", parts.clone()),
        ]))
    };
    assert_eq!(
        entered(" 29. 2. 2000 ").and_then(|v| n(&v, "day")),
        Some(29.)
    );
    assert_eq!(
        entered("01. 01. 0001").and_then(|v| n(&v, "year")),
        Some(1.)
    );
    for value in [
        "29. 2. 1900",
        "1.1.2026",
        "31. 4. 2025",
        "0. 1. 1",
        "14. 9. 275760",
        "1. 1. 2026x",
    ] {
        assert_eq!(entered(value), None, "{value}");
    }
}

#[test]
fn weekday_plan_and_wheels_keep_the_host_formats() {
    let plan = read(
        Action::Weekdays,
        r#"{"language":"en","letters":{"en":2},"start":0}"#,
    )
    .expect("week");
    assert_eq!(plan.string("weekday"), Some("short"));
    assert_eq!(plan.at("dates").items()[0], num(3. * DAY));
    assert_eq!(plan.at("dates").items().len(), 7);
    let rules = read(
        Action::WheelRules,
        r#"{"side":4,"columns":{"a":"weekday","b":"hour","c":"period"}}"#,
    )
    .expect("rules");
    assert_eq!(rules.at("weekday").string("of"), Some("date"));
    assert_eq!(rules.at("hour").at("digits"), &num(2.));
    assert!(rules.field("period").is_none());
}
