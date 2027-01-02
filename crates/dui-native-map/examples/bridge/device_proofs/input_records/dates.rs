//! Date facts at the content proof boundary, including the host time zone.
use super::*;
fn date(value: &V) -> V {
    json!({"$date":value})
}
fn facts(kind: &str, variant: &str, args: V) -> V {
    let mut control = json!({"kind":kind,"platform":"flutter","look":"flutter"});
    if !variant.is_empty() {
        control["variant"] = json!(variant)
    }
    json!(["calendarFacts", [control, args]])
}
#[test]
fn instants_calendar_days_and_week_start() {
    let dates = run(vec![
        json!(["dateOf", [1692230400000_i64]]),
        json!(["dateOf", ["2023-08-17"]]),
        json!(["dateOf", ["2024-02-01"]]),
        json!(["dateOf", ["2023-08-17T19:05:00Z", "Asia/Seoul"]]),
        json!(["dateOf", ["2023-08-17T19:05:00", "Asia/Seoul"]]),
        json!(["dateOf", ["soon"]]),
    ]);
    assert_eq!(dates[3], "2023-08-18T04:05:00.000Z");
    assert_eq!(dates[4], "2023-08-17T19:05:00.000Z");
    assert_eq!(dates[5], json!({"$undefined":true}));
    let picker = json!({"platform":"compose","look":"compose","kind":"date-picker"});
    let shown = run(vec![
        json!(["calendarFacts",[picker,{"selected":date(&dates[0])}]]),
        json!(["calendarFacts",[picker,{"selected":date(&dates[1]),"shown":date(&dates[2])}]]),
        json!(["calendarFacts",[{"platform":"android","look":"android-views","kind":"calendar"},{"selected":date(&dates[1]),"weekStart":1}]]),
    ]);
    assert_eq!(
        shown[0]["slots"],
        json!({"headline":["Aug 17, 2023"],"month":["August 2023"]})
    );
    assert_eq!(
        shown[0]["numbers"],
        json!({"days":31,"firstWeekday":2,"index":16})
    );
    assert_eq!(shown[1]["numbers"], json!({"days":29,"firstWeekday":4}));
    assert_eq!(
        shown[2]["slots"]["weekdays"],
        json!(["M", "T", "W", "T", "F", "S", "S"])
    );
    assert_eq!(shown[2]["numbers"]["firstWeekday"], 1);
}
#[test]
fn shared_years_and_range_headlines() {
    let dates = run(["2025-01-10", "2025-01-16", "2026-02-01"]
        .map(|s| json!(["dateOf", [s]]))
        .to_vec());
    let range = |mode: &str, i: usize| {
        facts(
            "date-picker",
            "range",
            json!({"mode":mode,"selected":date(&dates[0]),"end":date(&dates[i]),"today":date(&dates[i])}),
        )
    };
    let rows = run(vec![
        range("calendar", 1),
        range("input", 1),
        range("input", 2),
        facts(
            "date-picker",
            "range",
            json!({"mode":"input","selected":date(&dates[0])}),
        ),
    ]);
    for (row, expected) in rows.iter().zip([
        "Jan 10 – Jan 16, 2025",
        "Jan 10 – Jan 16",
        "Jan 10, 2025 – Feb 1, 2026",
    ]) {
        assert_eq!(row["slots"]["headline"][0], expected)
    }
    assert!(rows[3]["slots"]["headline"].get(0).is_none());
    let years = run([2020, 2034, 2025, 1990, 2060, 1991]
        .map(|year| json!(["dateOf",[{"year":year}]]))
        .to_vec());
    let year = |first: usize, last: usize, chosen: usize| {
        facts(
            "calendar",
            "years",
            json!({"first":date(&years[first]),"last":date(&years[last]),"selected":date(&years[chosen])}),
        )
    };
    let sets = run(vec![year(0, 1, 2), year(3, 4, 2), year(3, 4, 5)]);
    let short = sets[0]["slots"]["years"].as_array().expect("padded years");
    assert_eq!(short.len(), 18);
    assert_eq!(short[0], "2019");
    assert_eq!(short[17], "2036");
    assert_eq!(
        sets[0]["numbers"],
        json!({"index":6,"first-enabled":1,"last-enabled":15})
    );
    let long = sets[1]["slots"]["years"].as_array().expect("years");
    assert_eq!(long[0], "2017");
    assert_eq!(long.last(), Some(&json!("2060")));
    assert_eq!(sets[1]["numbers"], json!({"index":8}));
    assert_eq!(sets[2]["slots"]["years"][0], "1990");
}
#[test]
fn clocks_and_time_entry_mode() {
    let clock = |hour: i32| facts("time-picker", "", json!({"hour":hour,"minute":5}));
    let dialog = |mode: &str| json!(["convertWidget",["flutter",{"type":"material.TimePickerDialog","arguments":{"initialTime":{"type":"TimeOfDay","arguments":{"hour":7,"minute":5}},"initialEntryMode":format!("TimePickerEntryMode.{mode}"),"switchToInputEntryModeIcon":"K"}}]]);
    let mut rows = run(vec![
        clock(0),
        clock(12),
        clock(19),
        facts(
            "time-picker",
            "",
            json!({"hour":0,"minute":5,"is24Hour":true}),
        ),
    ]);
    rows.extend(run(["dial", "input", "dialOnly"].map(dialog).to_vec()));
    for (row, hour) in rows.iter().zip(["12", "12", "7"]) {
        assert_eq!(row["slots"]["hour"][0], hour)
    }
    assert!(rows[0].get("variant").is_none());
    assert_eq!(rows[1]["variant"], "pm");
    assert_eq!(
        rows[3],
        json!({"slots":{"hour":["00"],"minute":["05"]},"numbers":{"hour":0},"variant":"twenty-four"})
    );
    assert_eq!(rows[4]["control"]["kind"], "time-picker");
    assert_eq!(rows[5]["control"]["kind"], "time-input");
    assert_eq!(rows[4]["slots"]["mode-icon"], json!(["K"]));
    assert!(rows[5]["slots"].get("mode-icon").is_none());
    assert_eq!(rows[6]["control"]["numbers"]["mode-toggle"], 0);
}
