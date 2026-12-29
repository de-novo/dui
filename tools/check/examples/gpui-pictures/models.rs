use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

mod assets;
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
type Entries = Vec<(String, Value)>;

// serde_json::Value would sort the keys before we could observe cell order.
#[derive(Deserialize)]
struct Cells {
    #[serde(deserialize_with = "ordered")]
    cells: Entries,
}

fn ordered<'de, D: Deserializer<'de>>(input: D) -> std::result::Result<Entries, D::Error> {
    struct Fields;
    impl<'de> Visitor<'de> for Fields {
        type Value = Entries;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an object of cells")
        }
        fn visit_map<M: MapAccess<'de>>(
            self,
            mut map: M,
        ) -> std::result::Result<Entries, M::Error> {
            let mut fields = Vec::new();
            while let Some(pair) = map.next_entry()? {
                fields.push(pair);
            }
            Ok(fields)
        }
    }
    input.deserialize_map(Fields)
}

fn safe(name: &str) -> Result<&str> {
    if name.is_empty() || matches!(name, "." | "..") || name.contains(['/', '\\', '\0']) {
        return Err(format!("unsafe fixture name {name:?}").into());
    }
    Ok(name)
}

fn models_in(dir: &Path, origin: &str, prepared: &Path) -> Result<Entries> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?
            .file_name()
            .into_string()
            .map_err(|_| "non-UTF-8 fixture name")?;
        if name.starts_with("asset-") {
            fs::copy(dir.join(&name), prepared.join(safe(&name)?))?;
        }
        if name.ends_with(".json") && !name.ends_with(".assert.json") && name != "manifest.json" {
            names.push(name);
        }
    }
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut models = Vec::new();
    for name in names {
        let bytes = fs::read(dir.join(&name))?;
        match origin {
            "cell-sets" => {
                for (key, mut cell) in serde_json::from_slice::<Cells>(&bytes)?.cells {
                    let model = cell
                        .get_mut("model")
                        .ok_or_else(|| format!("{name}: missing model for {key}"))?
                        .take();
                    models.push((
                        format!("{}.json", safe(&key)?.replace('=', "--").replace(':', "@")),
                        model,
                    ));
                }
            }
            "pictures" => {
                let mut set: Value = serde_json::from_slice(&bytes)?;
                for (key, model) in set
                    .get_mut("models")
                    .and_then(Value::as_object_mut)
                    .ok_or("expected pictures.models object")?
                {
                    models.push((format!("{}.json", safe(key)?), model.take()));
                }
            }
            _ => models.push((name, serde_json::from_slice(&bytes)?)),
        }
    }
    if origin == "pictures" {
        models.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    }
    Ok(models)
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn defaults(model: &mut Value, height: Option<f64>) -> Result<()> {
    if !model.is_object() {
        return Err("expected model object".into());
    }
    let mut size = json!(16);
    if !model["components"].is_null() {
        for (index, component) in model["components"]
            .as_array_mut()
            .ok_or("expected components array")?
            .iter_mut()
            .enumerate()
        {
            if !component.is_object() {
                return Err("expected component object".into());
            }
            let Some(root) = component.get_mut("root") else {
                continue;
            };
            if root["style"].is_null() {
                continue;
            }
            let mut from = json!({"syntax":"inline","text":"comparison default"});
            if let Some(location) = root.get("location") {
                from["location"] = location.clone();
            }
            let style = root["style"]
                .as_array_mut()
                .ok_or("expected root.style array")?;
            if style.iter().any(|entry| !entry.is_object()) {
                return Err("expected style entry object".into());
            }
            let mut missing = |property: &str, value: Value| {
                if !style.iter().any(|entry| entry["property"] == property) {
                    style.insert(0, json!({"property":property,"value":value,"from":from}));
                }
            };
            missing("fontFamily", json!({"kind":"keyword","value":"Arial"}));
            if let Some(height) = height {
                // Match the numeric representation of the original model.
                let height = if height.fract() == 0.0 && height.abs() < 2_f64.powi(53) {
                    json!(height as i64)
                } else {
                    json!(height)
                };
                missing(
                    "lineHeight",
                    json!({"kind":"length","value":height,"unit":"px"}),
                );
            }
            if index == 0
                && let Some(entry) = style
                    .iter()
                    .rev()
                    .find(|e| e["property"] == "fontSize" && !truthy(&e["when"]))
            {
                let value = &entry["value"];
                if value["kind"] == "length" && value["unit"] == "px" {
                    if !value["value"].is_number() {
                        return Err("expected numeric font size".into());
                    }
                    size = value["value"].clone();
                }
            }
        }
    }
    let doc = &mut model["documentStyle"];
    if doc.is_null() {
        *doc = json!({});
    }
    if !doc.is_object() {
        return Err("expected documentStyle object".into());
    }
    if doc["rootFontSize"].is_null() {
        doc["rootFontSize"] = json!({"value":size,"unit":"px"});
    }
    if doc["colorScheme"].is_null() {
        doc["colorScheme"] = json!("light");
    }
    Ok(())
}

pub fn prepare(
    repo: &Path,
    out: &Path,
    dirs: Option<&[PathBuf]>,
    filters: Option<&[String]>,
    line_height: Option<f64>,
) -> Result<Vec<(String, String)>> {
    if line_height.is_some_and(|v| !v.is_finite()) {
        return Err("expected finite line height".into());
    }
    let fixtures = repo.join("adapters/render-web/fixtures");
    let defaults_dirs;
    let dirs = if let Some(dirs) = dirs {
        dirs
    } else {
        defaults_dirs = ["cells", "cell-sets", "pictures"]
            .map(|name| fixtures.join(name))
            .into_iter()
            .filter(|dir| dir.exists())
            .collect::<Vec<_>>();
        &defaults_dirs
    };
    let prepared = out.join("models");
    if prepared.is_symlink() {
        return Err("models directory is a symlink".into());
    }
    fs::create_dir_all(&prepared)?;
    if fs::read_dir(&prepared)?.next().is_some() {
        return Err("expected empty models directory".into());
    }
    let mut fonts = None;
    let mut positions = HashMap::<String, usize>::new();
    let mut result = Vec::<(String, String)>::new();
    for dir in dirs {
        let origin = safe(
            dir.file_name()
                .and_then(|n| n.to_str())
                .ok_or("missing fixture directory name")?,
        )?;
        for (name, mut model) in models_in(dir, origin, &prepared)? {
            if filters.is_some_and(|parts| !parts.iter().any(|part| name.contains(part))) {
                continue;
            }
            defaults(&mut model, line_height)?;
            assets::images(&mut model, &prepared)?;
            assets::fonts(&model, &fixtures, &prepared, &mut fonts)?;
            let own = if positions.contains_key(&name) {
                format!(
                    "{}@{origin}.json",
                    name.strip_suffix(".json").ok_or("missing JSON suffix")?
                )
            } else {
                name
            };
            fs::write(prepared.join(safe(&own)?), serde_json::to_vec(&model)?)?;
            if let Some(&index) = positions.get(&own) {
                result[index].1 = origin.to_owned();
            } else {
                positions.insert(own.clone(), result.len());
                result.push((own, origin.to_owned()));
            }
        }
    }
    Ok(result)
}
