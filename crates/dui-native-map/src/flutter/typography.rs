//! Typography keeps the table's style order. Script overrides win over
//! brightness overrides, and an explicit unit survives either override.
//! Flutter framework (BSD-3-Clause), <https://api.flutter.dev/flutter/material/Typography-class.html>.
use super::{Change, F, Result, Scope, V, fields, json, last, text};
use std::sync::LazyLock;

fn script<'a>(data: &'a F, locale: &str) -> &'a str {
    let lang = locale
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    data.at("scripts")
        .pairs()
        .iter()
        .find(|(_, languages)| languages.items().iter().any(|l| l.text() == Some(&lang)))
        .map_or("englishLike", |(k, _)| k)
}

fn style(data: &F, row: &F, color: &V, overrides: &V) -> V {
    let mut result = json!({});
    for (key, num) in data.at("fields").items().iter().zip(row.items()) {
        if let Some(k) = key.text()
            && num.number().is_some()
        {
            result[k] = num.to_json();
        }
    }
    if result["height"].as_f64().is_some_and(|n| n != 0.) {
        result["leadingDistribution"] = json!("even");
    }
    if let Some(obj) = result.as_object_mut() {
        for patch in [color, overrides] {
            if let Some(given) = patch.as_object() {
                obj.extend(given.clone());
            }
        }
        for (name, value) in obj {
            if value.get("value").is_none() {
                *value = if matches!(name.as_str(), "fontSize" | "letterSpacing" | "wordSpacing") {
                    json!({"value":value,"unit":"dp"})
                } else {
                    json!({"value":value})
                };
            }
        }
    }
    result
}

pub(super) fn styles(s: &Scope, c: &mut Change) -> Result<()> {
    static DATA: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
        serde_json::from_str(include_str!(
            "../../../../rules/input/flutter-typography.v1.json"
        ))
    });
    let data = DATA.as_ref().map_err(|e| e.to_string())?;
    let given = fields(s.value());
    let key = given["type"].as_str().unwrap_or("Typography.material2021");
    let generation = data
        .at("styles")
        .field(key)
        .ok_or_else(|| format!("{key} is not a typography of Flutter"))?;
    let has = |k: &&str| !given[*k].is_null();
    let name = if generation.has("dense") || ["englishLike", "dense", "tall"].iter().any(has) {
        script(
            data,
            text(s.around(&s.rule["locale"], "the language of the app")?),
        )
    } else {
        "englishLike"
    };
    let colors = if ["white", "black"].iter().any(has) {
        let dark =
            last(s.around(&s.rule["brightness"], "whether the theme is light or dark")?) == "dark";
        fields(&given[if dark { "white" } else { "black" }])
    } else {
        V::Null
    };
    let overrides = fields(&given[name]);
    let styles = generation
        .field(name)
        .unwrap_or_else(|| generation.at("englishLike"));
    for (k, row) in styles.pairs() {
        c.gives
            .push(s.give(style(data, row, &colors[k], &overrides[k]), json!({"on":k})));
    }
    Ok(())
}
