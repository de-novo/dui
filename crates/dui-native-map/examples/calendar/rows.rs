use super::*;

#[test]
fn uikit_date_time_and_duration_columns() {
    let c = json!({"platform":"ios","look":"uikit","kind":"date-picker","variant":"wheels"});
    let noon = date("2026-01-02T12:58Z");
    let mut german = c.clone();
    german["locale"] = json!("de-DE");
    let rows = checked(
        vec![
            facts(&c, json!({"selected":noon,"mode":"date"})),
            facts(&c, json!({"selected":noon,"mode":["date","hourAndMinute"]})),
            facts(
                &german,
                json!({"selected":date("2026-01-02T00:05Z"),"mode":"time"}),
            ),
            facts(&c, json!({"seconds":3900,"mode":"countDownTimer"})),
            facts(&c, json!({"mode":"countDownTimer"})),
        ],
        |bytes| {
            let results: dui_native_map::FactValue =
                serde_json::from_slice(bytes).expect("ordered results");
            let keys = results.items()[1]
                .at("slots")
                .pairs()
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>();
            assert_eq!(
                keys,
                [
                    "weekday-wheel",
                    "date-wheel",
                    "hour-wheel",
                    "minute-wheel",
                    "period-wheel"
                ]
            );
        },
    );
    let slots = &rows[0]["slots"];
    assert_eq!(
        slots["month-wheel"],
        json!([
            "September",
            "October",
            "November",
            "December",
            "January",
            "February",
            "March",
            "April",
            "May"
        ])
    );
    assert_eq!(
        slots["day-wheel"],
        json!(["29", "30", "31", "1", "2", "3", "4", "5", "6"])
    );
    assert_eq!(
        slice(&slots["year-wheel"], 3, 6),
        json!(["2025", "2026", "2027"])
    );
    let both = &rows[1]["slots"];
    assert_eq!(both.as_object().expect("slots").len(), 5);
    assert!(both.get("weekday-wheel").is_some() && both.get("period-wheel").is_some());
    assert_eq!(
        slice(&both["date-wheel"], 3, 6),
        json!(["Jan 1", "Jan 2", "Jan 3"])
    );
    assert_eq!(slice(&both["hour-wheel"], 3, 6), json!(["11", "12", "1"]));
    assert_eq!(
        slice(&both["minute-wheel"], 3, 7),
        json!(["57", "58", "59", "00"])
    );
    assert_eq!(rows[1]["numbers"]["period"], 1);
    assert_eq!(
        slice(&rows[2]["slots"]["hour-wheel"], 3, 6),
        json!(["23", "00", "01"])
    );
    assert!(rows[2]["slots"].get("period-wheel").is_none());
    assert_eq!(rows[2]["numbers"], json!({}));
    let timer = &rows[3]["slots"];
    assert_eq!(timer["hour-wheel"][4], "1");
    assert_eq!(timer["minute-wheel"][4], "5");
    assert_eq!(
        cells(timer, &["hour-unit", "minute-unit"]),
        json!([["hour"], ["min"]])
    );
    assert_eq!(rows[4]["slots"], json!({}));
}

#[test]
fn cupertino_closed_runs_and_intervals() {
    let c = json!({"platform":"flutter","look":"cupertino","kind":"date-picker"});
    let timer = json!({"platform":"flutter","look":"cupertino","kind":"time-picker"});
    let selected = date("2025-01-10");
    let limited = |end| {
        facts(
            &c,
            json!({"mode":"time","first":date("2025-01-10T08:20Z"),"selected":date("2025-01-10T09:30Z"),"last":date(end)}),
        )
    };
    let rows = run(vec![
        facts(&c, json!({"mode":"date","selected":date("2025-02-01")})),
        facts(
            &c,
            json!({"mode":"date","selected":selected,"first":date("2025-01-08"),"last":date("2025-03-05")}),
        ),
        facts(
            &c,
            json!({"mode":"date","selected":selected,"firstYear":2024,"lastYear":2026}),
        ),
        limited("2025-01-10T14:00Z"),
        limited("2025-01-10T21:15Z"),
        facts(
            &timer,
            json!({"seconds":3920,"minuteStep":5,"secondStep":10}),
        ),
        facts(&timer, json!({"seconds":320,"columns":"hm"})),
    ]);
    assert_eq!(
        rows[0]["slots"]["day"],
        json!(["28", "29", "30", "31", "1", "2", "3", "4", "5"])
    );
    assert_eq!(
        cells(
            &rows[0]["numbers"],
            &["day-row", "day-closed", "day-closed-end"]
        ),
        json!([4, 1, 3])
    );
    let widest = rows[0]["slots"]["month-widest"][0]
        .as_str()
        .expect("month text")
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(&widest[7..10], ["August", "September", "October"]);
    assert_eq!(
        cells(
            &rows[1]["numbers"],
            &[
                "month-closed-end",
                "month-closed-2",
                "year-closed-end",
                "year-closed-2"
            ]
        ),
        json!([3, 7, 3, 5])
    );
    assert_eq!(rows[2]["slots"]["year"], json!(["2024", "2025", "2026"]));
    assert_eq!(
        rows[3]["slots"]["hour"],
        json!(["5", "6", "7", "8", "9", "10", "11", "12", "1"])
    );
    assert_eq!(
        cells(
            &rows[3]["numbers"],
            &["hour-closed", "hour-closed-end", "period-closed"]
        ),
        json!([0, 2, 1])
    );
    assert!(rows[3]["numbers"].get("hour-closed-2").is_none());
    assert!(rows[4]["numbers"].get("period-closed").is_none());
    assert_eq!(
        rows[5]["slots"]["hour"],
        json!(["0", "1", "2", "3", "4", "5"])
    );
    assert_eq!(rows[5]["numbers"]["hour-row"], 1);
    assert_eq!(
        rows[5]["slots"]["minute"],
        json!(["45", "50", "55", "0", "5", "10", "15", "20", "25"])
    );
    assert_eq!(rows[5]["slots"]["hour-label"], json!(["hour"]));
    assert_eq!(rows[6]["slots"]["hour-label"], json!(["hours"]));
    assert!(rows[6]["slots"].get("second").is_none());
}

#[test]
fn android_boundaries_local_order_and_clock() {
    let c = json!({"platform":"android","look":"android-views","kind":"date-picker","variant":"spinner"});
    let mut clock = c.clone();
    clock["kind"] = json!("time-picker");
    let places = |language: &str| {
        let mut local = c.clone();
        local["locale"] = json!(language);
        facts(&local, json!({"selected":date("2026-04-15")}))
    };
    let first = date("2026-01-01");
    let rows = run(vec![
        facts(&c, json!({"selected":date("2026-04-30")})),
        facts(&c, json!({"selected":first,"first":first})),
        facts(&c, json!({"selected":date("2100-06-04")})),
        places("en-GB"),
        places("ko-KR"),
        facts(&clock, json!({"hour":12,"minute":0})),
        facts(&clock, json!({"hour":9,"minute":41,"is24Hour":true})),
        facts(&clock, json!({})),
    ]);
    assert_eq!(
        cells(&rows[0]["slots"], &["day", "month"]),
        json!([["29", "30", "01"], ["Mar", "Apr", "May"]])
    );
    assert_eq!(rows[0]["numbers"]["day-row"], 1);
    assert_eq!(
        cells(&rows[1]["slots"], &["month", "day", "year"]),
        json!([["Jan", "Feb"], ["01", "02"], ["2026", "2027"]])
    );
    assert_eq!(rows[1]["numbers"]["month-row"], 0);
    assert_eq!(rows[2]["slots"]["year"], json!(["2099", "2100"]));
    let names = ["year-place", "month-place", "day-place"];
    assert!(
        names
            .iter()
            .all(|name| rows[0]["numbers"].get(name).is_none())
    );
    assert_eq!(cells(&rows[3]["numbers"], &names), json!([2, 1, 0]));
    assert_eq!(cells(&rows[4]["numbers"], &names), json!([0, 1, 2]));
    assert_eq!(
        cells(&rows[5]["slots"], &["hour", "minute", "period"]),
        json!([["11", "12", "1"], ["59", "00", "01"], ["AM", "PM"]])
    );
    assert_eq!(rows[5]["numbers"]["period-row"], 1);
    assert_eq!(rows[6]["slots"]["hour"], json!(["08", "09", "10"]));
    assert!(rows[6]["slots"].get("period").is_none());
    assert_eq!(rows[7]["slots"], json!({}));
}

#[test]
fn wraparound_and_half_open_limits() {
    let numbers = |side, values: V| json!(["numbersAround",[{"side":side,"digits":2},values]]);
    let selected = date("2024-02-29T23:59Z");
    let rows = run(vec![
        numbers(3, json!({"count":24,"chosen":23})),
        numbers(1, json!({"count":2})),
        numbers(3, json!({})),
        numbers(3, json!({"count":0})),
        numbers(3, json!({"count":5,"chosen":5})),
        json!(["wheelsOf",[{"minute":{"rows":1,"digits":2}},{"first":selected,"selected":selected}]]),
        json!(["yearsOf",[{"columns":3,"above":2,"least":18},{"first":selected,"last":date("2024-02-29")}]]),
        json!(["wheelsOf",[{"second":{"rows":4,"digits":2}},{"selected":date("2024-02-29"),"words":{"wheels":{}},"secondStep":15},"en-US"]]),
    ]);
    assert_eq!(
        rows[0],
        json!({"slots":{"content":["20","21","22","23","00","01","02"]},"numbers":{"index":3}})
    );
    assert_eq!(rows[1]["slots"]["content"], json!(["01", "00", "01"]));
    for v in &rows[2..5] {
        assert_eq!(v, &json!({"slots":{},"numbers":{}}));
    }
    assert_eq!(rows[5]["slots"]["minute"], json!(["58", "59", "00"]));
    assert_eq!(
        rows[5]["numbers"],
        json!({"minute-row":1,"minute-closed":0,"minute-closed-end":0,"minute-closed-2":2,"minute-closed-2-end":2})
    );
    assert!(rows[6] == json!({"$undefined":true}));
    assert_eq!(
        rows[7]["slots"]["second"],
        json!(["00", "15", "30", "45", "00", "15", "30", "45", "00"])
    );
}
