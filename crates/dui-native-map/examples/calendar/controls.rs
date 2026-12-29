use super::*;

fn errors(node: &V) -> Vec<&str> {
    node["unresolvedStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|issue| issue["reason"].as_str().expect("reason"))
        .collect()
}

#[test]
fn flutter_selection_overlays_follow_column_order() {
    let band = |s| json!({"type":"widgets.Text","arguments":{"data":s}});
    let usual = json!({"result":[band("a"),band("b"),band("c")]});
    let picker = |overlay: V, ordered: bool| {
        let mut args = json!({"initialDateTime":"2025-01-10T09:30","mode":"date","selectionOverlayBuilder":overlay});
        if ordered {
            args["dateOrder"] = json!("ymd");
        }
        json!(["controlTree",[{"platform":"flutter","type":"cupertino.CupertinoDatePicker","arguments":args,"location":{"file":"app","line":1,"column":1}},{"$callback":{"style":[],"unresolvedStyle":[]}}]])
    };
    let rows = run(vec![
        picker(usual.clone(), false),
        picker(usual, true),
        picker(json!({"result":[null,band("b"),null]}), false),
        picker(json!("bandOf"), false),
        picker(json!({"result":[band("a")]}), false),
    ]);
    let bands = |v: &V| {
        let children = v["children"].as_array().expect("children");
        v["control"]["slots"]
            .as_object()
            .expect("slots")
            .iter()
            .filter_map(|(name, id)| {
                let column = name.strip_suffix("-selection")?;
                let child = children.iter().find(|c| c["id"] == id[0]).expect("band");
                Some(format!(
                    "{} {}",
                    column,
                    child["children"][0]["parts"][0]["value"]
                        .as_str()
                        .expect("word")
                ))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(bands(&rows[0]), ["day b", "month a", "year c"]);
    assert_eq!(bands(&rows[1]), ["day c", "month b", "year a"]);
    assert_eq!(bands(&rows[2]), ["day b"]);
    for i in [0, 2] {
        assert_eq!(rows[i]["control"]["numbers"]["banded"], 1);
    }
    assert!(errors(&rows[0]).is_empty());
    assert!(
        errors(&rows[3])[0].contains("selectionOverlayBuilder ")
            && errors(&rows[3])[0].contains("returns is not known")
    );
    assert!(errors(&rows[4])[0].contains("selectionOverlayBuilder"));
}

#[test]
fn compose_distinguishes_closed_days_from_unknown_callbacks() {
    let mut august = json!({});
    for day in 1..=31 {
        august[format!("2023-08-{day:02}")] = json!(day != 3 && day != 17);
    }
    let mut both = august.clone();
    for day in 1..=30 {
        both[format!("2023-09-{day:02}")] = json!(day != 1);
    }
    let code = |days: &V, years: V| {
        let mut args = json!({});
        if !days.is_null() {
            args["isSelectableDate"] = json!({"result":days});
        }
        if !years.is_null() {
            args["isSelectableYear"] = json!({"result":years});
        }
        json!({"type":"Allowed","arguments":args})
    };
    let query = |range, allowed: V| {
        let (kind, key) = if range {
            ("DateRangePicker", "selectedStartDateMillis")
        } else {
            ("DatePicker", "selectedDateMillis")
        };
        let state = json!({"type":format!("{kind}State"),"arguments":{(key):1692230400000_i64,"selectableDates":allowed}});
        json!(["controlTree",[{"platform":"compose","type":kind,"arguments":{"state":state},"location":{"file":"Main.kt","line":1,"column":1,"start":0,"end":1}},{"$callback":{}}]])
    };
    let rows = run(vec![
        query(false, code(&august, V::Null)),
        query(false, code(&august, json!({"2023":false}))),
        query(false, code(&V::Null, json!({"2023":true}))),
        query(false, json!("DatePickerDefaults.AllDates")),
        query(true, code(&both, V::Null)),
        query(true, code(&august, V::Null)),
        query(false, code(&json!({"2023-08-01":false}), V::Null)),
        query(false, json!({"type":"WeekDays"})),
    ]);
    let closed = |i: usize| {
        let mut v = rows[i]["control"]["numbers"].clone();
        v.as_object_mut()
            .expect("numbers")
            .retain(|name, _| name.contains("closed"));
        v
    };
    assert_eq!(closed(0), json!({"closed":2,"closed-2":16}));
    assert_eq!(closed(1).as_object().expect("closed").len(), 31);
    for i in [2, 3, 6] {
        assert_eq!(closed(i), json!({}));
    }
    for i in [0, 2, 3, 4] {
        assert!(errors(&rows[i]).is_empty());
    }
    assert_eq!(closed(4), json!({"closed":2,"closed-2":16,"next-closed":0}));
    for i in [5, 7] {
        assert_eq!(errors(&rows[i]).len(), 1);
    }
    assert_eq!(
        errors(&rows[6]),
        ["What the code in selectableDates of DatePicker returns is not known"]
    );
}
