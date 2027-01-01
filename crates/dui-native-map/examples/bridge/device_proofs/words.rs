//! Verify translated slots through the actual control tree and look tables.
use super::*;
fn picker() -> V {
    node(
        "material.DatePickerDialog",
        json!({"initialDate":"2025-01-10","firstDate":"2025-01-06","lastDate":"2025-01-25"}),
    )
}
fn screen(mut widget: V) -> V {
    widget["platform"] = json!("flutter");
    widget["location"] = json!({"file":"main.dart","line":1,"column":1});
    json!(["@screen.screen",[widget,{"$callback":{"style":[],"unresolvedStyle":[]}}]])
}
fn localized(locale: &str, child: V) -> V {
    screen(node(
        "widgets.Localizations",
        json!({"locale":locale,"child":child}),
    ))
}
fn all<'a>(node: &'a V, out: &mut Vec<&'a V>) {
    out.push(node);
    if let Some(children) = node["children"].as_array() {
        for child in children {
            all(child, out)
        }
    }
}
fn slots(screen: &V) -> V {
    let mut nodes = Vec::new();
    all(&screen["node"], &mut nodes);
    let owner = nodes
        .iter()
        .find(|n| n["control"].is_object())
        .expect("control");
    let mut result = json!({});
    if let Some(slots) = owner["control"]["slots"].as_object() {
        for (key, ids) in slots {
            let content: Vec<_> = ids
                .as_array()
                .expect("ids")
                .iter()
                .map(|id| {
                    let n = nodes.iter().find(|n| n["id"] == *id).expect("slot child");
                    n["parts"]
                        .as_array()
                        .expect("parts")
                        .iter()
                        .filter_map(|v| v["value"].as_str())
                        .collect::<String>()
                })
                .collect();
            result[key] = json!(content)
        }
    }
    result
}
#[test]
fn language_fallback_and_application_overrides() {
    let app = |locale: &str, supported: V| {
        screen(node(
            "material.MaterialApp",
            json!({"locale":locale,"supportedLocales":supported,"localizationsDelegates":["GlobalMaterialLocalizations.delegate"],"home":picker()}),
        ))
    };
    let mut input = picker();
    input["arguments"]["initialEntryMode"] = json!("DatePickerEntryMode.input");
    let words = node(
        "material.MaterialLocalizations",
        json!({"okButtonLabel":"Done"}),
    );
    let rows = run(vec![
        app("de", json!(["en", "de"])),
        screen(picker()),
        screen(node(
            "widgets.Localizations",
            json!({"locale":"de","delegates":[words],"child":picker()}),
        )),
        app("de_AT", json!(["en", "de"])),
        app("ko", json!(["de", "en"])),
        app("fr_CA", json!(["fr", "fr_CA"])),
        localized("de", input.clone()),
        localized("en", input.clone()),
        screen(node(
            "widgets.Localizations",
            json!({"locale":"en","delegates":["GlobalMaterialLocalizations.delegate"],"child":input}),
        )),
        localized("ug", picker()),
    ]);
    let s: Vec<_> = rows.iter().map(slots).collect();
    assert_eq!(
        rows[0]["language"],
        json!({"language":"de","source":"state"})
    );
    let mut nodes = Vec::new();
    all(&rows[0]["node"], &mut nodes);
    assert!(
        nodes
            .iter()
            .all(|n| n["unresolvedStyle"].as_array().is_none_or(Vec::is_empty))
    );
    assert_eq!(s[0]["title"], json!(["Datum auswählen"]));
    assert_eq!(s[0]["cancel"], json!(["Abbrechen"]));
    assert_eq!(s[0]["headline"], json!(["Fr., 10. Jan."]));
    assert_eq!(s[0]["month"], json!(["Januar 2025"]));
    assert_eq!(s[0]["weekdays"], json!(["M", "D", "M", "D", "F", "S", "S"]));
    assert_eq!(
        rows[1]["language"],
        json!({"language":"en","source":"default"})
    );
    assert!(s[1].get("title").is_none());
    assert_eq!(s[1]["headline"], json!(["Fri, Jan 10"]));
    assert_eq!(s[2]["confirm"], json!(["Done"]));
    assert_eq!(s[2]["cancel"], json!(["Abbrechen"]));
    for i in [3, 4] {
        assert_eq!(s[i]["title"], json!(["Datum auswählen"]))
    }
    assert_eq!(s[5]["title"], json!(["Sélectionner la date"]));
    for (i, value) in [(6, "10.1.2025"), (7, "01/10/2025"), (8, "1/10/2025")] {
        assert_eq!(s[i]["text"], json!([value]))
    }
    assert_eq!(s[9]["month"], json!(["January 2025"]));
    assert_eq!(s[9]["weekdays"], json!(["S", "M", "T", "W", "T", "F", "S"]));
    assert_ne!(s[9]["cancel"], json!(["Cancel"]));
}
#[test]
fn numbering_systems_for_days_dials_and_years() {
    let mut cases: Vec<_> = ["fa", "ne_NP", "de", "ar", "ar_EG"]
        .map(|l| localized(l, picker()))
        .into();
    for locale in ["fa", "mr", "de"] {
        cases.push(localized(
            locale,
            node(
                "material.TimePickerDialog",
                json!({"initialTime":node("material.TimeOfDay",json!({"hour":19,"minute":5}))}),
            ),
        ))
    }
    for locale in ["en", "ko", "hr", "ar"] {
        cases.push(localized(locale,node("material.YearPicker",json!({"firstDate":"2020-01-01","lastDate":"2034-12-31","selectedDate":"2025-01-10"}))))
    }
    let s: Vec<_> = run(cases).iter().map(slots).collect();
    let count = |i: usize, k: &str| {
        s[i].as_object()
            .expect("slots")
            .keys()
            .filter(|name| name.starts_with(k))
            .count()
    };
    assert_eq!(count(0, "day-"), 31);
    for (i, key, word) in [
        (0, "day-1", "۱"),
        (0, "day-20", "۲۰"),
        (0, "day-31", "۳۱"),
        (1, "day-12", "१२"),
        (4, "day-10", "١٠"),
        (5, "hour", "۱۹"),
        (5, "minute", "۰۵"),
        (5, "dial-00", "۰۰"),
        (5, "dial-23", "۲۳"),
        (6, "hour", "७"),
        (6, "minute", "०५"),
        (6, "dial-12", "१२"),
    ] {
        assert_eq!(s[i][key], json!([word]))
    }
    assert_eq!(count(2, "day-"), 0);
    assert_eq!(count(3, "day-"), 0);
    assert!(s[3]["month"][0].as_str().expect("month").contains("٢٠٢٥"));
    assert!(s[6].get("dial-13").is_none());
    assert_eq!(count(7, "dial-"), 0);
    for (i, value) in ["2020", "2020년", "2020.", "٢٠٢٠"].iter().enumerate() {
        assert_eq!(s[i + 8]["years"][1], *value)
    }
}
fn texts<'a>(value: &'a V, out: &mut Vec<&'a V>) {
    if let Some(items) = value.as_array() {
        for v in items {
            texts(v, out)
        }
    }
    if let Some(map) = value.as_object() {
        if value["text"].is_string() {
            out.push(&value["text"])
        }
        if let Some(words) = value["use"]["texts"].as_object() {
            out.extend(words.values())
        }
        for v in map.values() {
            texts(v, out)
        }
    }
}
fn parts<'a>(value: &'a V, out: &mut Vec<&'a V>) {
    out.push(value);
    if let Some(children) = value["parts"].as_array() {
        for v in children {
            parts(v, out)
        }
    }
}
#[test]
fn default_words_and_numeric_slots_exist_in_the_installed_looks() {
    let tables: [V; 3] = [
        include_str!("../../../../../rules/controls/flutter.v1.json"),
        include_str!("../../../../../rules/controls/material3.v1.json"),
        include_str!("../../../../../rules/controls/cupertino.v1.json"),
    ]
    .map(|s| serde_json::from_str(s).expect("table"));
    let rules: V = serde_json::from_str(include_str!(
        "../../../../../rules/input/content/flutter-words.v1.json"
    ))
    .expect("word rules");
    let labels = rules["platforms"]["flutter"]["words"]["slots"]
        .as_object()
        .expect("labels");
    let mut calls = Vec::new();
    let mut expected = Vec::new();
    for (name, slots) in labels {
        let mut parts = name.split(['/', ':']);
        let table = match parts.next() {
            Some("flutter") => 0,
            Some("material3") => 1,
            Some("cupertino") => 2,
            _ => panic!("unknown look {name}"),
        };
        let key = parts.next().expect("kind");
        let control = tables[table]["controls"]
            .get(key)
            .unwrap_or(&tables[1]["controls"][key]);
        let mut found = Vec::new();
        texts(control, &mut found);
        for key in slots
            .as_object()
            .expect("words")
            .values()
            .filter_map(V::as_str)
            .filter(|s| !s.is_empty())
        {
            calls.push(json!(["usualLabel", [key]]));
            expected.push((name, found.clone()));
        }
    }
    let actual = run(calls);
    assert_eq!(actual.len(), expected.len());
    for (word, (name, found)) in actual.iter().zip(expected) {
        assert!(found.contains(&word), "{name}: {word}");
    }
    let controls = &tables[0]["controls"];
    use dui_native_map::FactValue;
    fn day_slots(part: &FactValue) -> Option<&FactValue> {
        if let Some(key) = part
            .field("use")
            .filter(|v| v.field("kind").and_then(FactValue::text) == Some("calendar"))
        {
            return key.field("slots");
        }
        let FactValue::List(children) = part.field("parts")? else {
            return None;
        };
        children.iter().find_map(day_slots)
    }
    let ordered: FactValue = serde_json::from_str(include_str!(
        "../../../../../rules/controls/flutter.v1.json"
    ))
    .expect("ordered table");
    let picker = ordered
        .field("controls")
        .and_then(|v| v.field("date-picker"))
        .and_then(|v| v.field("root"))
        .expect("date picker");
    let FactValue::Record(slots) = day_slots(picker).expect("calendar") else {
        panic!("slots")
    };
    let mut days = Vec::new();
    for (k, v) in slots {
        assert_eq!(Some(k.as_str()), v.text());
        if k.starts_with("day-") {
            days.push(k.clone())
        }
    }
    assert_eq!(
        days,
        (1..=31).map(|n| format!("day-{n}")).collect::<Vec<_>>()
    );
    let mut parts_list = Vec::new();
    parts(&controls["time-picker"]["root"], &mut parts_list);
    let mut dial = std::collections::BTreeSet::new();
    for item in parts_list {
        if let Some(key) = item["slot"].as_str().and_then(|s| s.strip_prefix("dial-")) {
            assert_eq!(item["text"], key);
            dial.insert(key);
        }
    }
    assert_eq!(dial.len(), 24);
}
