//! Puts a cell's model into the state and the frame that its reference has in Chrome.

use super::{FIXTURES, STAGE, View};
use crate::Result;
use dui_core::{
    motion::{Moment, sample},
    source_model::SourceModel,
};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

/// Both sides draw text without a family of its own in this font. The thin strokes of a serif
/// face would differ by their smoothing alone.
pub const SANS: &str = "Liberation Sans";
/// Both sides draw `serif` in this font.
pub const SERIF: &str = "Liberation Serif";

pub fn model(view: &View, model: &Value) -> Result<Value> {
    let mut model = in_state(model.clone(), &view.spec["actions"])?;
    let input = &view.spec["input"];
    named_fonts(&mut model);
    scale_fonts(&mut model, input["fontScale"].as_f64().unwrap_or(1.0));
    framed(&mut model, view.normal_lines())?;
    let document = &mut model["documentStyle"];
    if document["rootFontSize"].is_null() {
        document["rootFontSize"] = json!({ "value": 16, "unit": "px" });
    }
    if let Some(scheme) = input["colorScheme"].as_str() {
        document["colorScheme"] = json!(scheme);
    }
    if view.spec["classic"] == true {
        model["environment"] = json!({
            "language": null, "languageSource": "unknown",
            // What Chrome takes from a box for its classic scrollbars on Linux.
            "scrollbar": { "type": "classic", "autoThickness": 15, "thinThickness": 10 },
        });
    }
    Ok(model)
}

/// The model of a style cell without the tested value. An element that has it carries a
/// contrast before it, which then counts.
pub fn without(cell: &str, model: &Value) -> Option<Value> {
    let (property, _) = cell.strip_prefix("style.")?.split_once('=')?;
    let mut plain = model.clone();
    drop_last(&mut plain, property);
    (plain != *model).then_some(plain)
}

fn drop_last(value: &mut Value, property: &str) {
    if let Some(style) = value.get_mut("style").and_then(Value::as_array_mut) {
        let mut own = style.iter().enumerate();
        let own = own
            .by_ref()
            .filter(|(_, entry)| entry["property"] == property);
        if let [_, .., (last, _)] = own.collect::<Vec<_>>()[..] {
            style.remove(last);
        }
    }
    each(value, |inner| drop_last(inner, property));
}

/// The model after what a person did: the pointer rests on the element, or a motion that
/// started at zero has run for a time.
fn in_state(mut model: Value, actions: &Value) -> Result<Value> {
    for action in actions.as_array().into_iter().flatten() {
        match action["type"].as_str().unwrap_or_default() {
            "mouseMove" => hovered(&mut model),
            "setMotionTime" => {
                let id = action["id"].as_str().ok_or("missing motion")?;
                let time_ms = action["time"].as_f64().ok_or("missing time")?;
                model = moved(&model, id, time_ms)?;
            }
            // The page's scheme comes with the input. The other actions start a motion, whose
            // time follows.
            "setEmulatedMedia" | "mouseDown" | "mouseUp" | "evaluate" | "waitFrame" => {}
            other => return Err(format!("unknown action {other:?}").into()),
        }
    }
    Ok(model)
}

fn moved(model: &Value, id: &str, time_ms: f64) -> Result<Value> {
    let model = SourceModel::from_json(&model.to_string())
        .map_err(|errors| format!("invalid model: {errors:?}"))?;
    let moment = Moment {
        time_ms,
        started: BTreeMap::from([(id.to_owned(), 0.0)]),
        ..Moment::default()
    };
    let sample = sample(&model, &moment, |_| BTreeMap::new());
    if !sample.notes.is_empty() {
        return Err(format!("the motion is not in the picture: {:?}", sample.notes).into());
    }
    Ok(serde_json::to_value(&sample.model)?)
}

/// Lets the styles hold that wait for the pointer.
fn hovered(value: &mut Value) {
    if let Some(when) = value.get_mut("when").and_then(Value::as_object_mut)
        && when.get("interaction").is_some_and(|what| what == "hover")
    {
        when.remove("interaction");
        if when.is_empty()
            && let Some(entry) = value.as_object_mut()
        {
            entry.remove("when");
        }
    }
    each(value, hovered);
}

pub fn named_fonts(value: &mut Value) {
    let family = value["property"] == "fontFamily" || value["property"] == "lineStrutFontFamily";
    if family && let Some(value) = value.get_mut("value") {
        family_value(value);
    }
    each(value, named_fonts);
}

/// The names of a family, which a token holds one level deeper.
fn family_value(value: &mut Value) {
    if let Some(resolved) = value.get_mut("resolved") {
        family_value(resolved);
    } else if let Some(names) = value["value"].as_str() {
        value["value"] = json!(with_serif(names));
    }
}

/// A list of families with the fixed font in the place of `serif`.
pub fn with_serif(names: &str) -> String {
    let name = |name: &str| {
        if name.trim() == "serif" {
            SERIF
        } else {
            name.trim()
        }
        .to_owned()
    };
    names.split(',').map(name).collect::<Vec<_>>().join(", ")
}

/// `sp` is a length of a font, times the font scale of the reader.
fn scale_fonts(value: &mut Value, scale: f64) {
    if value["unit"] == "sp"
        && let Some(size) = value["value"].as_f64()
    {
        value["value"] = json!(size * scale);
        value["unit"] = json!("px");
    }
    each(value, |inner| scale_fonts(inner, scale));
}

fn each(value: &mut Value, mut change: impl FnMut(&mut Value)) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(&mut change),
        Value::Object(items) => items.values_mut().for_each(&mut change),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The root inside a white box of the size of the stage, which cuts it off.
fn framed(model: &mut Value, normal_lines: bool) -> Result<()> {
    let root = model
        .pointer_mut("/components/0/root")
        .ok_or("missing root")?;
    let inner = root.take();
    let location = inner["location"].clone();
    let px = |value: usize| json!({ "kind": "length", "value": value, "unit": "px" });
    let word = |value: &str| json!({ "kind": "keyword", "value": value });
    let color = |value: &str| json!({ "kind": "color", "value": value });
    let style: Vec<Value> = [
        ("position", word("absolute")),
        ("top", px(0)),
        ("left", px(0)),
        ("width", px(STAGE.0)),
        ("height", px(STAGE.1)),
        ("overflowX", word("hidden")),
        ("overflowY", word("hidden")),
        ("fontFamily", word(SANS)),
        ("fontSize", px(16)),
        ("lineHeight", px(24)),
        ("color", color("#000000")),
        ("background", color("#ffffff")),
    ]
    .into_iter()
    .filter(|(property, _)| !(normal_lines && *property == "lineHeight"))
    .map(|(property, value)| {
        let from = json!({ "syntax": "inline", "text": "stage", "location": location });
        json!({ "property": property, "value": value, "from": from })
    })
    .collect();
    *root = json!({
        "kind": "element", "id": "cell-stage", "tag": "div", "location": location,
        "style": style, "children": [inner],
    });
    if model["documentStyle"].is_null() {
        model["documentStyle"] = Value::Object(Map::new());
    }
    Ok(())
}

/// Puts the pictures and fonts that the cells name into `folders`, under their archive names.
pub fn assets(repo: &Path, views: &[View], folders: &[&Path]) -> Result<()> {
    let mut files = BTreeMap::new();
    for name in ["cell-fonts", "cell-images"] {
        for entry in fs::read_dir(repo.join(FIXTURES).join(name))? {
            let bytes = fs::read(entry?.path())?;
            files.insert(format!("{:x}", Sha256::digest(&bytes)), bytes);
        }
    }
    for folder in folders {
        fs::create_dir_all(folder)?;
    }
    let mut named = BTreeMap::new();
    for view in views {
        references(&view.model, &mut named);
    }
    for (asset, digest) in named {
        if asset.contains(['/', '\\']) {
            return Err(format!("unsafe asset name {asset}").into());
        }
        let bytes = files
            .get(&digest)
            .ok_or_else(|| format!("no cell asset with sha256 {digest}"))?;
        for folder in folders {
            fs::write(folder.join(&asset), bytes)?;
        }
    }
    Ok(())
}

fn references(value: &Value, named: &mut BTreeMap<String, String>) {
    if value["kind"] == "asset"
        && let (Some(asset), Some(digest)) = (value["asset"].as_str(), value["sha256"].as_str())
    {
        named.insert(asset.to_owned(), digest.to_owned());
    }
    match value {
        Value::Array(items) => items.iter().for_each(|item| references(item, named)),
        Value::Object(items) => items.values().for_each(|item| references(item, named)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
