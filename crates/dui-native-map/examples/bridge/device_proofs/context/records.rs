//! Reconcile the surrounding-fact inventory with real case outputs and
//! verify named and physical display operations independently.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
fn rules() -> V {
    serde_json::from_str(include_str!(
        "../../../../../../rules/input/native-surroundings.v1.json"
    ))
    .expect("context registry")
}
fn array(v: &V) -> impl Iterator<Item = &V> {
    v.as_array().into_iter().flatten()
}
fn walk(v: &V, visit: &mut impl FnMut(&V)) {
    visit(v);
    for child in array(v).chain(v.as_object().into_iter().flat_map(|m| m.values())) {
        walk(child, visit)
    }
}
#[test]
fn unique_inputs_have_no_omission_failures() {
    let cases = run(vec![json!(["surroundingEntries", []])]);
    let mut keys = BTreeSet::new();
    for row in array(&cases[0]) {
        assert!(row[1].is_null(), "{row}");
        keys.insert(row[0].as_str().expect("input"));
    }
    let mut names = BTreeSet::new();
    for (platform, group) in rules()["platforms"].as_object().expect("platforms") {
        for rule in array(&group["rules"]) {
            for input in array(&rule["inputs"]) {
                let key = format!("{platform}\t{}", input.as_str().expect("path"));
                assert!(keys.contains(key.as_str()), "{key}");
                assert!(names.insert(key), "duplicate {input}")
            }
        }
    }
    assert!(!names.is_empty());
}
#[test]
fn local_names_and_borrowed_libraries() {
    let native: V =
        serde_json::from_str(include_str!("../../../../../../rules/input/native.v1.json"))
            .expect("native inputs");
    let mut known: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for entry in array(&native["entries"]) {
        let (platform, path) = entry["input"]
            .as_str()
            .expect("name")
            .split_once('/')
            .expect("platform prefix");
        known.entry(path).or_default().insert(platform);
    }
    let registry = rules();
    let mut candidates = vec![];
    let mut check = |platform: &str, rule: &V| {
        walk(rule, &mut |value| {
            if let Some(raw) = value.as_str() {
                let path = raw.split('@').next().expect("path");
                if known
                    .get(path)
                    .is_some_and(|platforms| !platforms.contains(platform))
                {
                    candidates.push(format!("{platform}/{path}"));
                }
            }
        })
    };
    for (platform, group) in registry["platforms"].as_object().expect("platforms") {
        for rule in array(&group["rules"]) {
            check(platform, rule)
        }
    }
    let mut changed = array(&registry["platforms"]["Android"]["rules"])
        .find(|r| r["by"] == "languageLine")
        .expect("language rule")
        .clone();
    changed["gives"] = json!({"height":"UIKit.NSParagraphStyle.minimumLineHeight@row"});
    check("Android", &changed);
    let actual = run(candidates
        .iter()
        .map(|key| json!(["@readers.defining", [key]]))
        .collect());
    let foreign: Vec<_> = candidates
        .iter()
        .zip(actual)
        .filter_map(|(name, result)| (result == name.as_str()).then_some(name.as_str()))
        .collect();
    assert_eq!(
        foreign,
        ["Android/UIKit.NSParagraphStyle.minimumLineHeight"]
    );
}
fn display(group: &V, entry: &V, seen: &mut BTreeSet<String>) {
    let names = [
        "leastWidth",
        "floating",
        "windowInDisplay",
        "freeWindow",
        "launcherCells",
        "cutout",
        "betweenBars",
        "fitInside",
        "fitOutside",
        "alignPlace",
        "pages",
        "windowWidth",
        "popupPlace",
        "layoutResult",
        "tabPlace",
        "selectionToolbar",
        "screenPoints",
        "hairline",
        "shiftOfAscent",
        "insets",
        "cells",
    ];
    let mut add = |by: &V| {
        if let Some(op) = by.as_str()
            && names.contains(&op)
        {
            seen.insert(op.to_owned());
        }
    };
    for fact in array(&entry["facts"]) {
        if let Some(rule) = array(&group["rules"])
            .filter(|r| array(&r["inputs"]).any(|v| v == &fact[0]))
            .last()
        {
            add(&rule["by"])
        }
        walk(&fact[1], &mut |value| {
            if let Some(api) = value["api"].as_str() {
                let base = api.rsplit_once('.').map_or(api, |(head, _)| head);
                let table = &group["values"];
                add(&table.get(api).unwrap_or(&table[base])["by"])
            }
        });
    }
    if array(&entry["around"]).any(|v| {
        group["screen"]["facts"]
            .as_object()
            .is_some_and(|m| m.values().any(|k| k == &v[0]))
    }) {
        seen.insert("screenPoints".into());
    }
}
#[test]
fn saved_results_and_display_operations() {
    let files = run(vec![json!(["surroundingFiles", []])]);
    let inventory = rules();
    let rows = run(array(&files[0])
        .map(|name| json!(["contextResults", [name]]))
        .collect());
    let mut seen = BTreeSet::new();
    for (name, file) in array(&files[0]).zip(rows) {
        let group = &inventory["platforms"][file["platform"].as_str().expect("platform")];
        for row in array(&file["cases"]) {
            assert_eq!(row["matches"], true, "{name} {}", row["entry"]["facts"]);
            if matches!(
                name.as_str(),
                Some("android.json" | "compose.json" | "flutter.json")
            ) {
                display(group, &row["entry"], &mut seen)
            }
        }
    }
    assert_eq!(seen.len(), 21, "{seen:?}");
}

// A copied entry point resolves its own fixture URL while symlinked imports
// still load the installed converter, rule data and Wasm from the checkout.
#[cfg(unix)]
#[test]
fn recording_is_opt_in_and_rechecks_the_written_cases() {
    use std::{fs, os::unix::fs::symlink, path::Path, process::Command};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("checkout");
    let dir = std::env::temp_dir().join(format!("dui-context-record-{}", std::process::id()));
    fs::create_dir(&dir).expect("isolated project");
    let adapters = dir.join("adapters/native-map");
    let fixtures = dir.join("fixtures/native-surroundings");
    fs::create_dir_all(&adapters).expect("host directory");
    fs::create_dir_all(&fixtures).expect("case directory");
    let source = root.join("adapters/native-map");
    for module in ["offline-styles.mts", "proof-host.mts", "rust.mts"] {
        symlink(source.join(module), adapters.join(module)).expect("installed module");
    }
    let host = adapters.join("context-proof.mts");
    fs::copy(source.join("context-proof.mts"), &host).expect("entry point");
    let file = fixtures.join("sample.json");
    let original = r#"{"platform":"Flutter","cases":[{"facts":[["widgets.Opacity.opacity",0.6]],"proves":{"facts/0":"widgets.Opacity.opacity"},"gives":[]}]}"#;
    fs::write(&file, original).expect("sample");
    let run = |args: &[&str]| {
        Command::new("node")
            .current_dir(&root)
            .arg(&host)
            .args(args)
            .output()
            .expect("context proof")
    };
    let check = run(&["--write=false"]);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert_eq!(check.stdout, b"1 inputs, 0 not proven\n");
    assert_eq!(fs::read_to_string(&file).expect("unchanged"), original);
    let write = run(&["--write"]);
    assert!(
        write.status.success(),
        "{}",
        String::from_utf8_lossy(&write.stderr)
    );
    assert_eq!(write.stdout, check.stdout);
    let data = fs::read_to_string(&file).expect("written fixture");
    let record: V = serde_json::from_str(&data).expect("valid JSON");
    assert_eq!(record["cases"][0]["gives"][0]["style"][0][0], "opacity");
    assert_eq!(record["cases"][0]["gives"][0]["style"][0][1]["value"], 0.6);
    assert!(data.ends_with("\n  ]\n}\n"));
    fs::write(&file, "{").expect("broken case");
    let invalid = run(&[]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("SyntaxError"));
    fs::remove_dir_all(dir).expect("remove isolated project");
}
