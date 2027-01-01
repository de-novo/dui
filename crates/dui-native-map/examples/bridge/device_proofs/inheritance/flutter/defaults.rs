//! Compare the serialized live trees before a Rust JSON map can reorder keys.
use super::*;
use std::collections::BTreeSet;
pub(super) fn read(file: &str) -> V {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(file);
    serde_json::from_slice(&std::fs::read(path).expect("fixture")).expect("JSON")
}
fn english(en: &V, library: &str, label: &str) -> V {
    match label {
        "narrowWeekdays" => en["dates"]["weekdays"].clone(),
        "firstDayOfWeekIndex" => json!(0),
        "timerPickerHourLabels" => json!(["hour", "hours"]),
        "timerPickerMinuteLabels" => json!(["min."]),
        "timerPickerSecondLabels" => json!(["sec."]),
        _ => en[library]
            .get(label)
            .unwrap_or_else(|| panic!("missing {label}"))
            .clone(),
    }
}
#[test]
fn default_delegates_and_english_words_reach_the_same_places() {
    let fixtures = read("fixtures/native-content/flutter-words.json");
    let table = read("rules/input/flutter-words.v1.json");
    let mut requests = vec![json!(["adapters/native-map/proof-host.mts#proofPorts", []])];
    let mut labels = vec![];
    for case in list(&fixtures["cases"]) {
        for (path, inputs) in case["proves"].as_object().expect("proofs") {
            let fields: Vec<_> = path.split('/').collect();
            let ["arguments", "delegates", index, "arguments", label] = fields.as_slice() else {
                continue;
            };
            if list(inputs).is_empty() {
                continue;
            }
            let index = index.parse::<usize>().expect("delegate index");
            let label = *label;
            let mut widget = case["widget"].clone();
            widget["environment"] = case
                .get("environment")
                .cloned()
                .unwrap_or_else(|| json!({"$undefined":true}));
            let kind = widget["arguments"]["delegates"][index]["type"]
                .as_str()
                .expect("localizations");
            let library = kind.split_once('.').expect("library").0;
            let usual = english(&table["languages"]["en"], library, label);
            labels.push((format!("{library}.{label}"), usual.clone()));
            let mut default = widget.clone();
            default["arguments"]["delegates"][index]["type"] =
                json!(kind.replacen('.', ".Default", 1));
            let mut without = widget.clone();
            without["arguments"]["delegates"][index]["arguments"]
                .as_object_mut()
                .expect("labels")
                .remove(label);
            let mut explicit = widget.clone();
            explicit["arguments"]["delegates"][index]["arguments"][label] = usual;
            for input in [widget, default, without, explicit] {
                let at = requests.len();
                requests.push(tree(input));
                requests.push(json!(["invoke",[{"$reply":[0,"serialize"]},{"$reply":[at]}]]));
            }
        }
    }
    let results = run(requests);
    let mut places = BTreeSet::new();
    for ((label, usual), group) in labels.into_iter().zip(results[1..].as_chunks::<8>().0) {
        let drawn = |i: usize| group[i * 2 + 1].as_str().expect("serialized tree");
        assert_eq!(drawn(0), drawn(1), "{label}");
        assert_eq!(drawn(2), drawn(3), "{label}");
        assert_ne!(drawn(0), drawn(2), "{label}");
        if usual.is_string() && !label.ends_with("Order") {
            let encoded = usual.to_string();
            assert!(
                drawn(2)
                    .to_uppercase()
                    .contains(&encoded[1..encoded.len() - 1].to_uppercase()),
                "{label}"
            );
        }
        places.insert(label);
    }
    assert_eq!(places.len(), 120);
}
