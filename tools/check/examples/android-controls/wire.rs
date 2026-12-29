//! The archived JSON is byte-compared. Preserve the field order of each
//! record and of the shape source trees used for provenance hashes.
use super::*;
use serde::{
    Serialize, Serializer,
    ser::{SerializeMap, SerializeSeq},
};

pub struct Wire<'a>(pub &'a V);
impl Serialize for Wire<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let v = self.0;
        if let Some(items) = v.as_array() {
            let mut seq = s.serialize_seq(Some(items.len()))?;
            for item in items {
                seq.serialize_element(&Wire(item))?;
            }
            return seq.end();
        }
        let Some(obj) = v.as_object() else {
            return v.serialize(s);
        };
        let has = |k: &str| obj.contains_key(k);
        let keys = if has("sdkBounds") {
            "key kind property name phase amount width height direct sdkBounds modelBounds sdkEffect modelEffect alternate modelAlternate issues removed auto"
        } else if has("vsOmitted") && has("pixels") {
            "pixels issues vsOmitted"
        } else if has("strokeCase") {
            "key property group source other omitted expected deleted name form strokeCase issues sourceError alternateError omissionError baseChange direct removed wrong effect sdkEffect vsOmitted"
        } else if has("reasons") {
            "key name property form basis collision direct removed effect reasons"
        } else if has("change") {
            "key id change all sdk"
        } else if has("rgba") {
            "diff wrong issues model rgba"
        } else if has("unrenderable") {
            "property text reason unrenderable"
        } else if has("phase") {
            "kind property name phase amount width height"
        } else if has("stroke") {
            "source stroke root"
        } else if has("tag") {
            match v["id"].as_str() {
                Some("root") => "tag kind id location style children",
                Some("room" | "scope") => "kind id tag location style children",
                _ => "id kind tag location children style",
            }
        } else if has("syntax") {
            "syntax text location"
        } else if has("column") {
            "file line column start end"
        } else if has("from") {
            "property value from"
        } else if has("kind") {
            "kind value unit"
        } else {
            ""
        };
        let mut map = s.serialize_map(Some(obj.len()))?;
        for k in keys.split_whitespace() {
            if let Some(value) = obj.get(k) {
                // The frame and font context use {kind,unit,value}. Shape
                // overrides and defaults use {kind,value,unit}.
                if k == "value"
                    && value["unit"] == "px"
                    && v["property"].as_str().is_some_and(|p| {
                        matches!(p, "width" | "height" | "fontSize") || p.starts_with("padding")
                    })
                {
                    map.serialize_entry(k, value)?;
                } else {
                    map.serialize_entry(k, &Wire(value))?;
                }
            }
        }
        for (k, value) in obj {
            if !keys.split_whitespace().any(|key| key == k) {
                // The frame and font context use {kind,unit,value}. Shape
                // overrides and defaults use {kind,value,unit}.
                if k == "value"
                    && value["unit"] == "px"
                    && v["property"].as_str().is_some_and(|p| {
                        matches!(p, "width" | "height" | "fontSize") || p.starts_with("padding")
                    })
                {
                    map.serialize_entry(k, value)?;
                } else {
                    map.serialize_entry(k, &Wire(value))?;
                }
            }
        }
        map.end()
    }
}

pub fn write(path: &Path, rows: &[V], compact: bool) -> Result<()> {
    let rows: Vec<_> = rows.iter().map(Wire).collect();
    if compact {
        fs::write(path, format!("{}\n", serde_json::to_string(&rows)?))?;
    } else {
        save(path, &rows)?;
    }
    Ok(())
}
