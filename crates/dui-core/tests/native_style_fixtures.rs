//! Every declaration the offline native converter records in `fixtures/native-styles`
//! must be a value the model accepts for its property. The converter is JavaScript, so
//! this is the check that its outputs follow the Rust model's value rules.

use dui_core::source_model::{StyleProperty, StyleValue, accepts_style_value};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};

/// Collects `[property, value]` pairs and `{property, value}` declarations found under
/// any `style` array.
fn declarations<'a>(json: &'a Value, found: &mut Vec<(&'a Value, &'a Value)>) {
    match json {
        Value::Object(map) => {
            for (key, value) in map {
                if key == "style"
                    && let Value::Array(items) = value
                {
                    for item in items {
                        match item {
                            Value::Array(pair) if pair.len() == 2 => {
                                found.push((&pair[0], &pair[1]))
                            }
                            Value::Object(declaration) => {
                                if let (Some(property), Some(value)) =
                                    (declaration.get("property"), declaration.get("value"))
                                {
                                    found.push((property, value));
                                }
                            }
                            _ => panic!("unexpected style item {item}"),
                        }
                    }
                } else {
                    declarations(value, found);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| declarations(item, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

#[test]
fn recorded_native_conversions_are_model_values() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/native-styles");
    let mut checked = 0;
    let mut rejected = BTreeSet::new();
    let mut files: Vec<_> = fs::read_dir(&directory)
        .expect("fixture directory")
        .map(|entry| entry.expect("fixture entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    for file in files {
        let text = fs::read_to_string(&file).expect("fixture text");
        let json: Value = serde_json::from_str(&text).expect("fixture JSON");
        let mut found = Vec::new();
        declarations(&json, &mut found);
        for (property, value) in found {
            let parsed: StyleProperty = serde_json::from_value(property.clone())
                .unwrap_or_else(|error| panic!("{}: {property}: {error}", file.display()));
            let style: StyleValue = serde_json::from_value(value.clone())
                .unwrap_or_else(|error| panic!("{}: {value}: {error}", file.display()));
            if !accepts_style_value(parsed, &style) {
                rejected.insert(format!(
                    "{}: {property} does not accept {value}",
                    file.display()
                ));
            }
            checked += 1;
        }
    }
    assert!(rejected.is_empty(), "{rejected:#?}");
    assert!(checked > 100, "only {checked} declarations checked");
}
