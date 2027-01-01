//! Resolve each alias from the defining sample, including its companion facts.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn read(path: &str) -> V {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    data(&std::fs::read_to_string(path).expect("inventory"))
}
fn groups() -> impl Iterator<Item = V> {
    ["flutter", "desktop", "react-native"]
        .into_iter()
        .flat_map(|name| {
            let mut file = read(&format!("rules/input/native-inputs/{name}.v1.json"));
            std::mem::take(file["platforms"].as_array_mut().expect("platforms"))
        })
}
fn rows(v: &V) -> impl Iterator<Item = &V> {
    v.as_array().into_iter().flatten()
}
#[test]
fn gap_reasons_and_bundle_sources() {
    let registry = read("rules/input/native.v1.json");
    let tables = serde_json::to_value(dui_native_map::inputs::INPUTS.as_ref().expect("inputs"))
        .expect("tables");
    let mut names: BTreeSet<_> = items(&registry["entries"])
        .iter()
        .map(|e| e["input"].as_str().expect("input"))
        .collect();
    for field in ["aliases", "bundles"] {
        names.extend(
            tables[field]
                .as_object()
                .expect("table")
                .keys()
                .map(String::as_str),
        );
    }
    for group in groups() {
        let platform = group["platform"].as_str().expect("platform");
        assert!(
            group["source"]["reference"]
                .as_str()
                .expect("reference")
                .starts_with("https://")
        );
        for gap in items(&group["unconverted"]) {
            let reason = gap["reason"].as_str().expect("reason");
            assert!(
                registry["reasons"][reason]
                    .as_str()
                    .is_some_and(|s| !s.is_empty()),
                "{reason}"
            );
            for path in items(&gap["inputs"]) {
                let key = format!("{platform}/{}", path.as_str().expect("path"));
                assert_eq!(tables["gaps"][&key]["reason"], reason, "{key}");
            }
        }
        for bundle in rows(&group["bundles"]) {
            let prefix = format!("{platform}/{}.", bundle["of"].as_str().expect("type"));
            assert!(names.iter().any(|n| n.starts_with(&prefix)), "{prefix}");
        }
    }
}

struct Comparison {
    input: String,
    target: String,
    state: V,
    part: bool,
    defining: V,
    alias: V,
}
fn check(batch: &mut Vec<Comparison>) {
    let requests = batch
        .iter_mut()
        .flat_map(|pair| [pair.defining.take(), pair.alias.take()])
        .collect();
    let results = run(requests);
    for (pair, both) in batch.drain(..).zip(results.as_chunks::<2>().0) {
        let expected = if pair.part {
            &both[0]["parts"][0]
        } else {
            &both[0]
        };
        let selection;
        let actual = if pair.target == "selectedText" {
            let mut style = both[1]["style"].clone();
            for declaration in style.as_array_mut().expect("selection style") {
                if let Some(when) = declaration.get_mut("when").and_then(V::as_object_mut) {
                    when.remove("highlight");
                    if when.is_empty() {
                        declaration
                            .as_object_mut()
                            .expect("declaration")
                            .remove("when");
                    }
                }
            }
            selection = json!({"on":pair.target,"state":pair.state,"style":style});
            &selection
        } else if pair.target.is_empty() && pair.state.is_null() {
            &both[1]
        } else {
            &both[1]["parts"][0]
        };
        assert_eq!(
            actual["on"].as_str(),
            (!pair.target.is_empty()).then_some(pair.target.as_str()),
            "{}",
            pair.input
        );
        assert_eq!(actual["state"], pair.state, "{}", pair.input);
        assert_eq!(
            items(&actual["style"]),
            items(&expected["style"]),
            "{}",
            pair.input
        );
    }
}
#[test]
fn defining_samples_and_aliases_agree() {
    let registry = read("rules/input/native.v1.json");
    let entries: BTreeMap<_, _> = items(&registry["entries"])
        .iter()
        .map(|v| (v["input"].as_str().expect("input"), v))
        .collect();
    let file = read("fixtures/native-styles/samples.json");
    let mut samples = BTreeMap::<_, Vec<_>>::new();
    for sample in items(&file) {
        samples
            .entry(sample["input"].as_str().expect("sample key"))
            .or_default()
            .push(sample);
    }
    let mut batch = vec![];
    let mut compared = 0;
    for group in groups() {
        let platform = group["platform"].as_str().expect("platform");
        for alias in rows(&group["aliases"]) {
            let name = alias["as"].as_str().expect("defining input");
            let key = format!("{platform}/{name}");
            let entry = entries[key.as_str()];
            let target = [&alias["on"], &entry["on"]]
                .into_iter()
                .filter_map(V::as_str)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("/");
            for sample in samples.get(key.as_str()).into_iter().flatten() {
                let mut facts = vec![];
                for other in rows(&sample["with"]) {
                    let path = other[0].as_str().expect("companion");
                    facts.push(json!([&path[platform.len() + 1..], other[1]]));
                }
                if !facts.is_empty() && (!target.is_empty() || !alias["state"].is_null()) {
                    continue;
                }
                let mut extra = json!({"direction":"ltr"});
                if !sample["parent"].is_null() {
                    extra["parent"] = sample["parent"].clone();
                }
                let convert = |path: &str| {
                    let mut inputs = facts.clone();
                    inputs.push(json!([path, sample["value"], sample["unit"], extra]));
                    request(platform, &V::Array(inputs), false, false)
                };
                for path in items(&alias["inputs"]) {
                    let path = path.as_str().expect("alias");
                    batch.push(Comparison {
                        input: format!("{platform}/{path}"),
                        target: target.clone(),
                        state: alias["state"].clone(),
                        part: entry["on"].is_string(),
                        defining: convert(name),
                        alias: convert(path),
                    });
                    compared += 1;
                    if batch.len() == 1024 {
                        check(&mut batch);
                    }
                }
            }
        }
    }
    if !batch.is_empty() {
        check(&mut batch);
    }
    assert!(compared > 1500, "{compared}");
}
#[test]
fn browser_property_inventory() {
    let file = read("rules/browser-chromium-support.v1.json");
    let list = &file["properties"];
    let known = |name: &str| {
        list.get(name).is_some() || rows(list).any(|p| p.get("name").unwrap_or(p) == name)
    };
    for name in [
        "corner",
        "corner-top",
        "corner-top-left",
        "corner-start-start",
        "corner-block-end",
        "corner-inline-start",
    ] {
        assert!(known(name), "{name}");
    }
    for name in [
        "fit-tolerance",
        "line-clamp",
        "mask-border",
        "hanging-punctuation",
        "line-grid",
        "wrap-inside",
    ] {
        assert!(!known(name), "{name}");
    }
}
