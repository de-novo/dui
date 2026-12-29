use super::*;

#[test]
fn regional_weeks_and_adjacent_days() {
    let around = |m: &str, days, first, leads| json!(["daysAround",[date(m),{"days":days,"firstWeekday":first},{"weeks":6,"leads":leads}]]);
    let week = |year, locale| json!(["weekOf",[{"yearForWeekOfYear":year,"weekOfYear":1},locale]]);
    let rows = run(vec![
        around("2026-01-02", 31, 4, false),
        around("2026-02-10", 28, 0, false),
        around("2026-02-10", 28, 0, true),
        json!(["weekdayNames",[0,"en-US",{"letters":{"en":2}}]]),
        json!(["weekdayNames",[1,"de-DE",{"letters":{"en":2}}]]),
        json!(["weekStartOf", ["en-US"]]),
        json!(["weekStartOf", ["de-DE"]]),
        week(2026, "en-US"),
        week(2026, "de-DE"),
        week(2027, "de-DE"),
        week(2021, "en-US"),
        week(2021, "de-DE"),
        json!(["weekOf",[{"yearForWeekOfYear":2021,"weekOfYear":1},"de-DE",0]]),
        json!(["decorationsOf",[date("2026-01-02"),[{"date":date("2026-01-09"),"decoration":"a"},{"date":date("2026-02-09"),"decoration":"b"}]]]),
    ]);
    assert_eq!(rows[0]["before"], json!(["28", "29", "30", "31"]));
    assert_eq!(rows[0]["after"], json!(["1", "2", "3", "4", "5", "6", "7"]));
    assert!(rows[1].get("before").is_none());
    assert_eq!(rows[2]["before"][0], "25");
    for key in ["before", "after"] {
        assert_eq!(rows[2][key].as_array().expect("days").len(), 7);
    }
    assert_eq!(slice(&rows[3], 0, 2), json!(["Su", "Mo"]));
    assert_eq!(slice(&rows[4], 0, 3), json!(["M", "D", "M"]));
    assert_eq!(&rows[5..7], &[json!(0), json!(1)]);
    for (v, (start, end)) in rows[7..].iter().zip([
        ("2025-12-28", "2026-01-03"),
        ("2025-12-29", "2026-01-04"),
        ("2027-01-04", "2027-01-10"),
        ("2020-12-27", "2021-01-02"),
        ("2021-01-04", "2021-01-10"),
    ]) {
        assert_eq!(v["selected"], format!("{start}T00:00:00.000Z"));
        assert_eq!(v["end"], format!("{end}T00:00:00.000Z"));
    }
    assert_eq!(rows[12]["end"], "2021-01-09T00:00:00.000Z");
    assert_eq!(rows[13], json!({"decoration-9":["a"]}));
}

#[test]
fn leap_day_limits_and_following_month() {
    let shown = date("2024-02-14");
    let grid = |selected, filled| json!(["daysOf",[{"shown":shown,"selected":selected,"end":date("2024-03-01"),"weekStart":1,"isFilled":filled}]]);
    let range = |start, days| {
        facts(
            &json!({"platform":"macos","look":"appkit","kind":"calendar"}),
            json!({"selected":date(start),"choice":"range","interval":days*86400,"mode":"yearMonthDay"}),
        )
    };
    let rows = run(vec![
        grid(date("2024-01-31"), false),
        grid(shown.clone(), true),
        json!(["closedDays",[{"shown":shown,"allowed":{"days":{}}}]]),
        json!(["closedDays",[{"shown":shown,"allowed":{"years":{"2024":false}}}]]),
        json!(["following",[{"shown":date("2024-12-01"),"selected":date("2024-12-30"),"end":date("2025-01-02")}]]),
        json!(["following",[{"shown":date("2025-01-01"),"selected":date("2025-01-10"),"end":date("2025-01-16")}]]),
        range("2026-01-02", 3),
        range("2026-01-29", 6),
        facts(
            &json!({"platform":"macos","look":"appkit","kind":"calendar"}),
            json!({"selected":date("2026-01-02"),"interval":86400,"mode":"yearMonthDay"}),
        ),
        json!(["closedDays",[{"shown":shown,"allowed":null}]]),
    ]);
    assert_eq!(
        rows[0],
        json!({"days":29,"firstWeekday":3,"index":-1,"range-end":29})
    );
    assert_eq!(
        rows[1],
        json!({"days":29,"firstWeekday":3,"index":13,"range-end":28})
    );
    assert!(rows[2] == json!({"$undefined":true}));
    assert_eq!(rows[3]["closed-29"], 28);
    assert_eq!(
        rows[4],
        json!({"shown":"2025-01-01T00:00:00.000Z","numbers":{"next-days":31,"next-firstWeekday":3,"next-index":-1,"next-range-end":1}})
    );
    assert!(rows[5]["numbers"].get("next-index").is_none());
    assert_eq!(rows[6]["numbers"]["range-end"], 4);
    assert_eq!(rows[7]["numbers"]["range-end"], 30);
    assert!(rows[8]["numbers"].get("range-end").is_none());
    assert_eq!(rows[9], json!({}));
}

#[test]
fn dates_zones_and_unset_values() {
    let ny = |t: V| json!(["dateOf", [t, "America/New_York"]]);
    let picker =
        json!({"platform":"flutter","look":"flutter","kind":"date-picker","variant":"range"});
    let rows = run(vec![
        ny(json!("2024-03-10T06:59:59Z")),
        ny(json!("2024-03-10T07:00:00Z")),
        ny(json!("2024-03-10T02:30")),
        ny(json!("2024-11-03T01:30-04:00")),
        ny(json!("2024-11-03T01:30-05:00")),
        ny(json!(0)),
        json!(["dateIn",["2/29/1900",{"$intl":"en-US"}]]),
        json!(["dateIn",["2/29/2000",{"$intl":"en-US"}]]),
        json!(["dateOf", ["2/29/1900"]]),
        json!(["dateOf",[{"year":2024,"day":1.5}]]),
        json!(["secondsOf",[{"minutes":{"$number":"infinity"}}]]),
        json!(["isCalendarValue", ["weekStart", 8]]),
        json!(["isCalendarValue", ["selectedFormat", "yyyy-MM-dd"]]),
        json!(["isCalendarValue", ["lastYear", null]]),
        json!(["calendarOf",[picker,{"words":{"unset":{"each":["From","To"]}},"today":"2023-12-31","first":"2024-02-29"}]]),
        facts(&picker, json!({})),
        facts(
            &json!({"platform":"flutter","look":"flutter","kind":"date-picker"}),
            json!({"mode":"missing"}),
        ),
    ]);
    assert_eq!(rows[0], "2024-03-10T01:59:59.000Z");
    assert_eq!(rows[1], "2024-03-10T03:00:00.000Z");
    assert_eq!(rows[2], "2024-03-10T02:30:00.000Z");
    assert_eq!(rows[3], rows[4]);
    assert_eq!(rows[5], "1969-12-31T19:00:00.000Z");
    assert!(rows[6] == json!({"$undefined":true}));
    assert_eq!(rows[7], "2000-02-29T00:00:00.000Z");
    assert_eq!(rows[8], "1900-03-01T00:00:00.000Z");
    assert_eq!(
        json!(&rows[9..14]),
        json!([{"$undefined":true},{"$undefined":true}, false, false, true])
    );
    assert_eq!(
        rows[14]["slots"],
        json!({"headline":["From – To"],"month":["February 2024"]})
    );
    assert_eq!(rows[14]["numbers"]["headline-unset"], 1);
    assert_eq!(rows[15]["slots"], json!({}));
    assert!(rows[16] == json!({"$undefined":true}));
}

#[test]
fn date_fields_keep_each_localized_mark() {
    let query = |mode: V, locale: &str| {
        facts(
            &json!({"platform":"macos","look":"appkit","kind":"date-picker","locale":locale}),
            json!({"selected":date("2026-01-02T09:41Z"),"mode":mode}),
        )
    };
    let rows = run(vec![
        query(json!(["yearMonthDay"]), "en-US"),
        query(json!(["yearMonthDay", "hourMinute"]), "en-US"),
        query(json!(["hourMinute"]), "en-US"),
        query(json!(["yearMonthDay", "hourMinute"]), "de-DE"),
        query(json!(["hourMinute"]), "de-DE"),
        query(json!(["era"]), "en-US"),
    ]);
    let parts = |i: usize, key: &str| {
        rows[i]["slots"]["text"]
            .as_array()
            .expect("fields")
            .iter()
            .map(|field| {
                assert_eq!(field["control"]["kind"], "date-field");
                if key == "text" {
                    field["slots"]["content"][0].as_str().expect("text")
                } else {
                    field["control"]["variant"].as_str().expect("variant")
                }
            })
            .collect::<Vec<_>>()
            .join("|")
    };
    assert_eq!(parts(0, "text"), "1|/|2|/|2026");
    assert_eq!(parts(0, "kind"), "month|mark|day|mark|year");
    assert_eq!(parts(1, "text"), "1|/|2|/|2026|, |9|:|41|\u{202f}|AM");
    assert_eq!(parts(2, "kind"), "hour|time-mark|minute|mark|period");
    assert_eq!(parts(3, "text"), "2|.|1|.|2026|, |09|:|41");
    assert_eq!(parts(4, "kind"), "hour-24|time-mark|minute");
    assert!(rows[5] == json!({"$undefined":true}));
}

#[test]
fn repeated_plans_keep_the_current_locale_words_and_range() {
    let request = |locale: &str, interval: u32, first: &str| {
        facts(
            &json!({"platform":"macos","look":"appkit","kind":"calendar","locale":locale}),
            json!({"selected":date("2000-02-01T00:00Z"),"choice":"range","interval":interval,
                   "words":{"weekdays":[first,"b","c","d","e","f","g"]}}),
        )
    };
    let rows = run(vec![
        request("en-US", 86400, "a"),
        request("de-DE", 172800, "z"),
        request("en-US", 259200, "sun"),
    ]);
    for (row, first, end) in [(&rows[0], "a", 1), (&rows[1], "b", 2), (&rows[2], "sun", 3)] {
        assert_eq!(row["slots"]["weekdays"][0], first);
        assert_eq!(row["numbers"]["range-end"], end);
    }
}

#[test]
fn wide_numeric_rows_keep_the_hosts_string_limit() {
    let rows = run(vec![json!(["wheelsOf", [
        {"day":{"rows":0,"digits":256}}, {"selected":date("2024-02-29T00:00Z")}, "en-US"
    ]])]);
    assert_eq!(rows[0]["slots"]["day"][0], format!("{:0>256}", 29));
}
