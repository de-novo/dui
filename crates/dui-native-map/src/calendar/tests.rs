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
