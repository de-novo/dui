//! Slot and number updates for pictures supplied by the application.
use serde_json::{Value as V, json};

fn across(slots: &mut V, slot: &str, value: &V) -> Option<()> {
    if value.is_null() {
        return Some(());
    }
    let mut node = value.clone();
    node["type"].as_str()?;
    node["declares"] = json!([["width", "100%"], ["replacedContentFit", "fill"]]);
    slots[slot] = json!([node]);
    Some(())
}

pub fn updates(name: &str, value: &V, rule: &V) -> Option<V> {
    let mut slots = json!({});
    let mut numbers = json!({});
    match name {
        "across" => across(&mut slots, rule["across"].as_str()?, value)?,
        "byState" => {
            for entry in value.as_array()? {
                let key = entry["at"]
                    .as_str()
                    .and_then(|s| s.rsplit('.').next())
                    .map(str::to_owned)
                    .unwrap_or_else(|| entry["at"].to_string());
                across(
                    &mut slots,
                    rule["byState"][key].as_str()?,
                    entry.get("value")?,
                )?;
            }
        }
        "pictureWidth" => {
            if !value.is_null() {
                let w = value["arguments"]["size"]["width"].as_f64()?;
                if w < 0. {
                    return None;
                }
                numbers[rule["pictureWidth"].as_str()?] = json!(w);
            }
        }
        _ => return None,
    }
    Some(json!({"slots":slots,"numbers":numbers}))
}
