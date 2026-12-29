//! Rebuild only the Flutter look's measured theme entries. Run from the repository root:
//! cargo run --locked -p dui-check --example flutter_theme [-- --write]
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};
use std::{collections::BTreeMap, env, error::Error, fs};

const LOOK: &str = "rules/controls/flutter.v1.json";
const RECORD: &str = "rules/controls/measured/flutter-theme.v1.json";
const SOURCE: &str = "flutterTheme";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Theme {
    schema_version: u32,
    system: String,
    revision: String,
    platform: String,
    text_scale: f64,
    colors: BTreeMap<String, Pair>,
    text: BTreeMap<String, Metrics>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    light: String,
    dark: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Metrics {
    font_family: String,
    font_size: f64,
    height: f64,
    font_weight: u16,
    letter_spacing: f64,
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;

// Keep other tokens (including their author overrides) and the formatting of all controls.
fn replace(look: &str, field: &str, roles: BTreeMap<String, Value>) -> Result<String> {
    let fields: BTreeMap<&str, &RawValue> = serde_json::from_str(look)?;
    let raw = fields
        .get(field)
        .ok_or_else(|| format!("missing {field}"))?
        .get();
    let mut entries: BTreeMap<String, Value> = serde_json::from_str(raw)?;
    entries.retain(|_, entry| entry["source"] != SOURCE);
    for (name, value) in roles {
        if entries.insert(name.clone(), value).is_some() {
            return Err(format!("another source owns {field}.{name}").into());
        }
    }
    // The workspace may enable serde_json's preserve_order in another package.
    for entry in entries.values_mut() {
        entry.sort_all_objects();
    }
    let lines = entries
        .iter()
        .map(|(name, entry)| format!("    {}: {entry}", json!(name)))
        .collect::<Vec<_>>()
        .join(",\n");
    // RawValue borrows this exact object, even if another field has identical JSON.
    let start = raw.as_ptr() as usize - look.as_ptr() as usize;
    let mut result = look.to_owned();
    result.replace_range(start..start + raw.len(), &format!("{{\n{lines}\n  }}"));
    Ok(result)
}

fn generate(look: &str, theme: Theme) -> Result<String> {
    let table: Value = serde_json::from_str(look)?;
    if theme.schema_version != 1
        || theme.system != table["system"]
        || theme.revision.is_empty()
        || theme.platform != "android"
        || theme.text_scale != 1.0
        || table["look"] != "flutter"
        || table["textUnit"] != "sp"
        || table["lineHeightScales"] != true
    {
        return Err("measurement does not describe the Flutter look".into());
    }
    let mut colors = BTreeMap::new();
    for (mut role, pair) in theme.colors {
        if role == "onInverseSurface" {
            role = "inverseOnSurface".into();
        }
        let token = json!({"light": pair.light, "dark": pair.dark, "source": SOURCE});
        if colors.insert(role.clone(), token).is_some() {
            return Err(format!("duplicate color {role}").into());
        }
    }
    let mut text = BTreeMap::new();
    for (name, m) in theme.text {
        if m.font_family != table["base"]["fontFamily"] {
            return Err(format!("unexpected font for {name}").into());
        }
        // Preserve Flutter's multiplier through font-size overrides. The layout engine
        // rounds a line after scaling, so rounding to whole sp here would lose information.
        let line = (m.font_size * m.height * 10_000.0).round() / 10_000.0;
        text.insert(
            name,
            json!({"source": SOURCE, "style": {
                "fontSize": m.font_size, "lineHeight": line,
                "fontWeight": m.font_weight, "letterSpacing": m.letter_spacing
            }}),
        );
    }
    replace(&replace(look, "colors", colors)?, "text", text)
}

fn main() -> Result<()> {
    let look = fs::read_to_string(LOOK)?;
    let next = generate(&look, serde_json::from_str(&fs::read_to_string(RECORD)?)?)?;
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [flag] if flag == "--write" => fs::write(LOOK, next)?,
        [] if next == look => println!("Flutter theme matches {RECORD}"),
        [] => return Err(format!("{LOOK} needs regeneration").into()),
        _ => return Err("expected --write or no arguments".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../../rules/controls/measured/flutter-theme.v1.json");
    const TABLE: &str = include_str!("../../../rules/controls/flutter.v1.json");

    #[test]
    fn recorded_roles_are_current_and_missing_roles_do_not_linger() -> Result<()> {
        let mut theme: Theme = serde_json::from_str(SAMPLE)?;
        let mut expected: Value = serde_json::from_str(TABLE)?;
        assert_eq!(generate(TABLE, serde_json::from_str(SAMPLE)?)?, TABLE);
        for (field, name) in [("colors", "primary"), ("text", "bodyLarge")] {
            assert_eq!(expected[field][name]["source"], SOURCE);
            expected[field]
                .as_object_mut()
                .expect("role table")
                .remove(name);
        }
        theme.colors.remove("primary");
        theme.text.remove("bodyLarge");
        let reduced: Value = serde_json::from_str(&generate(TABLE, theme)?)?;
        assert_eq!(reduced, expected);
        Ok(())
    }

    #[test]
    fn unrelated_sdk_or_font_cannot_supply_the_look() -> Result<()> {
        let mut theme: Theme = serde_json::from_str(SAMPLE)?;
        theme.system.push_str("-other");
        assert!(generate(TABLE, theme).is_err());
        let mut theme: Theme = serde_json::from_str(SAMPLE)?;
        theme
            .text
            .get_mut("bodyLarge")
            .expect("body")
            .font_family
            .clear();
        assert!(generate(TABLE, theme).is_err());
        Ok(())
    }
}
