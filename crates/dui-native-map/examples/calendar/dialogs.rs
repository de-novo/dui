use super::*;

fn day(year: u32, month: u8, day: u8) -> V {
    json!({"type":"DateTime","arguments":{"year":year,"month":month,"day":day}})
}
fn widget(kind: &str, extra: V) -> V {
    let mut args = match kind {
        "TimePickerDialog" => {
            json!({"initialTime":{"type":"TimeOfDay","arguments":{"hour":7,"minute":5}},"initialEntryMode":"TimePickerEntryMode.input"})
        }
        "DateRangePickerDialog" => {
            json!({"initialDateRange":{"type":"DateTimeRange","arguments":{"start":day(2025,1,10),"end":day(2025,1,16)}},"initialEntryMode":"DatePickerEntryMode.input"})
        }
        _ => json!({"initialDate":day(2025,1,10)}),
    };
    if kind != "TimePickerDialog" {
        args["firstDate"] = day(2020, 1, 1);
        args["lastDate"] = day(2034, 12, 31);
    }
    for (key, v) in extra.as_object().expect("arguments") {
        args[key] = v.clone();
    }
    json!(["convertWidget",["flutter",{"type":format!("material.{kind}"),"arguments":args}]])
}
fn single(entered: &str) -> V {
    widget(
        "DatePickerDialog",
        json!({"entered":entered,"initialEntryMode":"DatePickerEntryMode.input"}),
    )
}
fn pick(node: &V, keys: &[&str]) -> V {
    V::Array(
        keys.iter()
            .map(|&key| node["slots"][key][0].clone())
            .collect(),
    )
}

#[test]
fn invalid_text_custom_messages_and_range_headlines() {
    let own = |kind, entered: V| {
        widget(
            kind,
            json!({"entered":entered,"initialEntryMode":"DatePickerEntryMode.input","errorFormatText":"No date","errorInvalidText":"Not then","errorInvalidRangeText":"Turn it"}),
        )
    };
    let range = "DateRangePickerDialog";
    let rows = run(vec![
        single("1/"),
        single("02/30/2025"),
        single("01/10/2019"),
        own("DatePickerDialog", json!("1/")),
        own(range, json!(["1/", "01/10/2019"])),
        own(range, json!(["01/16/2025", "01/10/2025"])),
        widget(
            "TimePickerDialog",
            json!({"entered":["13","05"],"errorInvalidText":"No time"}),
        ),
        widget(range, json!({"entered":["01/16/2025","01/10/2025"]})),
        widget(range, json!({"entered":["1/","01/16/2025"]})),
        widget("InputDatePickerFormField", json!({"entered":"01/10/2019"})),
    ]);
    for (v, (input, error)) in rows.iter().zip([
        ("1/", "Invalid format."),
        ("02/30/2025", "Invalid format."),
        ("01/10/2019", "Out of range."),
    ]) {
        assert_eq!(
            pick(v, &["headline", "text", "supporting-text"]),
            json!(["Fri, Jan 10", input, error])
        );
        assert_eq!(v["control"]["numbers"], json!({"error":1}));
    }
    for (i, expected) in [
        (3, "No date"),
        (4, "No date"),
        (5, "Turn it"),
        (6, "No time"),
    ] {
        assert_eq!(rows[i]["slots"]["supporting-text"][0], expected);
    }
    assert_eq!(rows[4]["slots"]["supporting-text-end"][0], "Not then");
    assert_eq!(
        pick(&rows[7], &["headline", "supporting-text"]),
        json!(["Jan 16 – Jan 10, 2025", "Invalid range."])
    );
    assert!(rows[7]["slots"].get("supporting-text-end").is_none());
    assert_eq!(rows[7]["control"]["numbers"], json!({"error":1}));
    assert_eq!(
        pick(&rows[8], &["headline", "text", "text-end"]),
        json!(["Date Range", "1/", "01/16/2025"])
    );
    assert_eq!(rows[9]["control"]["state"], json!(["error"]));
    assert_eq!(
        pick(&rows[9], &["text", "supporting-text"]),
        json!(["01/10/2019", "Out of range."])
    );
}

#[test]
fn empty_fields_valid_dialogs_and_year_mode() {
    let time = |h, m| widget("TimePickerDialog", json!({"entered":[h,m]}));
    let years = json!({"initialCalendarMode":"DatePickerMode.year"});
    let read = |text, locale| json!(["dateIn",[text,{"$intl":locale}]]);
    let mut rows = run(vec![
        single("01/11/2025"),
        time("12", "59"),
        time("13", "05"),
        time("0", "60"),
        time("7", ""),
        widget("TimePickerDialog", json!({"emptyInitialInput":true})),
        widget(
            "TimePickerDialog",
            json!({"emptyInitialInput":true,"initialEntryMode":"TimePickerEntryMode.dial"}),
        ),
        widget("CalendarDatePicker", years.clone()),
        widget("DatePickerDialog", years),
        widget(
            "DatePickerDialog",
            json!({"initialCalendarMode":"DatePickerMode.year","initialEntryMode":"DatePickerEntryMode.input"}),
        ),
    ]);
    // A batch of dates alone needs no Node.
    rows.extend(run(vec![
        read("10.1.2025", "de"),
        read("1/10/2025", "en"),
        read("1/10/2025", "de"),
        read("2/29/2025", "en"),
    ]));
    for v in &rows[..2] {
        assert!(v["open"].to_string().contains("argument entered"));
    }
    assert_eq!(rows[2]["control"]["numbers"], json!({"hour-error":1}));
    assert_eq!(
        rows[3]["control"]["numbers"],
        json!({"hour-error":1,"minute-error":1})
    );
    assert_eq!(rows[4]["control"]["numbers"], json!({"minute-error":1}));
    for key in ["hour", "minute"] {
        assert!(rows[5]["slots"].get(key).is_none());
    }
    assert_eq!(rows[6]["slots"]["hour"][0], "7");
    for v in &rows[7..9] {
        assert_eq!(v["control"]["variant"], "picking-year");
        assert_eq!(v["slots"]["years"].as_array().expect("years").len(), 18);
        assert_eq!(v["slots"]["years"][0], "2019");
        assert_eq!(v["control"]["numbers"]["index"], 6);
    }
    assert_eq!(rows[9]["control"]["variant"], "input");
    for v in &rows[10..12] {
        assert_eq!(v, "2025-01-10T00:00:00.000Z");
    }
    assert!(rows[12] == json!({"$undefined":true}) && rows[13] == json!({"$undefined":true}));
}
