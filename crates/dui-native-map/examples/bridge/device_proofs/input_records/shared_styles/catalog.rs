use super::*;
use std::collections::{BTreeMap, BTreeSet};
const FILE: &str = "rules/input/native.v1.json";
fn name(entry: &V) -> &str {
    entry["input"].as_str().expect("input")
}
#[test]
fn registered_writes_and_unconverted_reasons() {
    let inventory = read(FILE);
    let matrix = read("rules/support-matrix.v1.json");
    assert!(
        list(&matrix["inputConverters"]["entries"])
            .iter()
            .any(|p| p == FILE)
    );
    let properties: BTreeSet<_> = list(&matrix["modelProperties"])
        .iter()
        .map(|p| p["property"].as_str().expect("property"))
        .collect();
    let entries = list(&inventory["entries"]);
    let gaps = list(&inventory["unconverted"]);
    let compare = |a: &V, b: &V| name(a).encode_utf16().cmp(name(b).encode_utf16());
    assert!(entries.windows(2).all(|w| compare(&w[0], &w[1]).is_lt()));
    assert!(gaps.windows(2).all(|w| !compare(&w[0], &w[1]).is_gt()));
    let known: BTreeSet<_> = entries.iter().map(name).collect();
    for gap in gaps {
        assert!(!known.contains(name(gap)));
        assert!(
            inventory["reasons"]
                .get(gap["reason"].as_str().expect("reason"))
                .is_some()
        );
    }
    let mut requests: Vec<_> = entries
        .iter()
        .map(|e| json!(["inputWrites", [name(e)]]))
        .collect();
    let gap = &gaps[0];
    requests.push(convert(vec![fact(name(gap), json!(1), None)]));
    let results = run(requests);
    for (entry, writes) in entries.iter().zip(&results) {
        for write in list(writes) {
            assert!(
                properties.contains(write["property"].as_str().expect("destination")),
                "{entry} {write}"
            );
        }
        if entry["writes"] == json!([]) {
            assert!(
                !entry["noEffect"].is_null() && entry["noEffect"] != false,
                "{entry}"
            );
        }
    }
    let reason = &inventory["reasons"][gap["reason"].as_str().expect("reason")];
    assert_eq!(
        results[entries.len()]["unresolvedStyle"][0]["reason"],
        format!("Not converted: {}", reason.as_str().expect("gap reason"))
    );
}
#[test]
fn recorded_samples_still_cover_every_binding() {
    let data = read("fixtures/native-styles/samples.json");
    let current = run(vec![json!([
        "scripts/platforms/native-samples.mjs#samples",
        []
    ])]);
    assert_eq!(data, current[0]);
    let mut samples = BTreeMap::<_, bool>::new();
    for sample in list(&data) {
        *samples.entry(name(sample)).or_default() |= !list(&sample["style"]).is_empty();
    }
    for entry in list(&read(FILE)["entries"]) {
        if entry["part"].is_null() || entry["part"] == false {
            let has_style = samples
                .get(name(entry))
                .unwrap_or_else(|| panic!("missing sample {entry}"));
            assert!(*has_style || entry["writes"] == json!([]), "{entry}");
        }
    }
}
#[test]
fn all_native_style_fixtures() {
    let mut cases = vec![];
    let mut requests = vec![];
    let mut files = 0;
    for file in fs::read_dir(root().join("fixtures/native-styles")).expect("fixtures") {
        let file = file.expect("fixture");
        if file.file_name() == "samples.json" {
            continue;
        }
        files += 1;
        let data: V = serde_json::from_slice(&fs::read(file.path()).expect("read case"))
            .expect("fixture JSON");
        for case in list(&data["cases"]) {
            requests.push(convert(
                list(&case["facts"])
                    .iter()
                    .map(|f| fact(name(f), f["value"].clone(), f["unit"].as_str()))
                    .collect(),
            ));
            cases.push((file.file_name(), case.clone()));
        }
    }
    assert!(files > 0);
    for ((file, case), result) in cases.into_iter().zip(run(requests)) {
        let style: V = list(&result["style"])
            .iter()
            .map(|d| json!({"property":d["property"],"value":d["value"]}))
            .collect();
        assert_eq!(style, case["style"], "{file:?} {}", case["name"]);
        assert_eq!(
            json!(list(&result["unresolvedStyle"]).len()),
            case["unresolved"],
            "{file:?} {}",
            case["name"]
        );
    }
}

// Preserve the existing standalone coverage command and inherit its diagnostics.
#[test]
fn linked_inputs_change_an_accepted_destination() {
    let status = Command::new(env!("CARGO"))
        .args([
            "run",
            "--locked",
            "--quiet",
            "-p",
            "dui-native-map",
            "--example",
            "native-input-coverage",
            "--",
            "node",
        ])
        .current_dir(root())
        .status()
        .expect("native input coverage");
    assert!(status.success(), "{status}");
}
