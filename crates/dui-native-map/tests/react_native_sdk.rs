//! Offline audit of the host package, independent of the moving inventory in
//! scripts/platforms/sources.json. For a pin change, verify the host tarball,
//! run catalog.extract on Libraries/StyleSheet/{StyleSheetTypes,private/_TransformStyle}.js
//! and deduplicate by owner and name. Cross-check types_generated (including
//! ImageStyle's Omit) and both private/_StyleSheetTypesOverrides files. All
//! five override records are empty in 0.89.1. Keywords are the closed literal
//! unions, expanding BlendMode, FontWeight and ImageResizeMode.
use dui_native_map::inputs::INPUTS;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Sdk {
    package: String,
    sha256: String,
    fields: BTreeMap<String, BTreeSet<String>>,
    keywords: BTreeMap<String, BTreeSet<String>>,
}

fn sdk() -> Sdk {
    serde_json::from_str(include_str!("react_native_0_89_1.json")).expect("style declarations")
}

fn entries() -> BTreeMap<String, Value> {
    #[derive(Deserialize)]
    struct Registry {
        entries: Vec<Value>,
    }
    let table: Registry = serde_json::from_str(include_str!("../../../rules/input/native.v1.json"))
        .expect("native registry");
    table
        .entries
        .into_iter()
        .filter_map(|rule| {
            let path = rule["input"]
                .as_str()?
                .strip_prefix("ReactNative/")?
                .to_owned();
            Some((path, rule))
        })
        .collect()
}

const UNMAPPED: [&str; 3] = [
    "TextStyle.userSelect",
    "ViewStyle.cursor",
    "ViewStyle.pointerEvents",
];

#[test]
fn runtime_fields_and_inventory_only_fields_are_distinct() {
    let sdk = sdk();
    let host = include_str!("../../../scripts/platforms/react-native-host/README.md");
    assert!(host.contains(&sdk.package) && host.contains(&sdk.sha256));
    let db = INPUTS.as_ref().expect("input tables");
    let mut expected = BTreeSet::new();
    for (owner, fields) in &sdk.fields {
        for field in fields {
            let path = format!("{owner}.{field}");
            if UNMAPPED.contains(&path.as_str()) {
                continue;
            }
            if owner == "ViewStyle" {
                for child in ["TextStyle", "ImageStyle"] {
                    if !sdk.fields[child].contains(field) {
                        assert_eq!(
                            db.lookup(&format!("ReactNative/{child}.{field}")).2,
                            db.lookup(&format!("ReactNative/{path}")).2
                        );
                    }
                }
            }
            expected.insert(path);
        }
    }
    for end in ["", "Start", "End"] {
        for edge in ["Block", "Inline"] {
            expected.insert(format!("ViewStyle.border{edge}{end}Width"));
        }
        expected.insert(format!("ViewStyle.borderInline{end}Color"));
    }
    let aliases: Value = serde_json::from_str(include_str!(
        "../../../rules/input/native-inputs/react-native.v1.json"
    ))
    .expect("React Native aliases");
    let mut registered: BTreeSet<_> = entries().into_keys().collect();
    for alias in aliases["platforms"][0]["aliases"]
        .as_array()
        .expect("aliases")
    {
        for input in alias["inputs"].as_array().expect("inputs") {
            registered.insert(input.as_str().expect("alias name").to_owned());
        }
    }
    assert_eq!(registered, expected);
}

#[test]
fn keyword_coverage_accounts_for_unrepresentable_values() {
    let rules = entries();
    for (path, mut words) in sdk().keywords {
        if UNMAPPED.contains(&path.as_str()) {
            continue;
        }
        // Fabric's attributedstring/conversions.h accepts regular, normal,
        // bold and numeric weights. The other named weights fall back.
        if path == "TextStyle.fontWeight" {
            for name in [
                "black",
                "condensed",
                "condensedBold",
                "heavy",
                "light",
                "medium",
                "semibold",
                "thin",
                "ultralight",
            ] {
                assert!(words.remove(name));
            }
        }
        if path == "ImageStyle.resizeMode" {
            // Tiling an image is not a replaced-content fit.
            assert!(words.remove("repeat"));
        }
        let rule = &rules[path.as_str()];
        let writes = rule["writes"]
            .as_array()
            .map_or(std::slice::from_ref(rule), Vec::as_slice);
        let mut seen = BTreeSet::new();
        for write in writes {
            if let Some(values) = write["values"].as_object() {
                seen.extend(values.keys().cloned());
            }
            if let Some(skipped) = write["skip"].as_array() {
                seen.extend(
                    skipped
                        .iter()
                        .map(|v| v.as_str().expect("skipped keyword").to_owned()),
                );
            }
        }
        assert_eq!(seen, words, "{path}");
    }
}
