//! Keep the public archive files byte-comparable with the SDK replay instructions.
//! serde_json maps can be sorted or insertion ordered depending on workspace features.
use super::*;
use serde::{Serialize, Serializer, ser::SerializeMap};
struct Record<'a>(&'a V);
impl Serialize for Record<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self.0 {
            V::Array(rows) => s.collect_seq(rows.iter().map(Record)),
            V::Object(fields) => {
                let order = if fields.contains_key("finding") {
                    "width height scale cell basis value changed omission difference finding"
                } else if fields.contains_key("given") {
                    "property given width height scale direct change omission control hostOff hostChange drawnOff drawnChange"
                } else if fields.contains_key("form") {
                    "property name width height scale form basis amount other"
                } else if fields.contains_key("state") {
                    "w h z state amount initial result changed"
                } else if fields.contains_key("visible") {
                    "w h z visible rows"
                } else if fields.contains_key("unit") {
                    "unit value basis"
                } else if fields.contains_key("differences") {
                    "w h z name changed differences"
                } else if fields.contains_key("asymmetric") {
                    "w h z name r pixels asymmetric paintedRedError areaRedError"
                } else if fields.contains_key("boxes") {
                    "name pixels boxes texts"
                } else if fields.contains_key("gt2") {
                    "count gt2 peak"
                } else if fields.contains_key("id") {
                    "id kind tag x y width height border padding"
                } else {
                    "left top right bottom"
                };
                let mut map = s.serialize_map(Some(fields.len()))?;
                for key in order.split_whitespace() {
                    if let Some(value) = fields.get(key) {
                        map.serialize_entry(key, &Record(value))?
                    }
                }
                for (key, value) in fields {
                    if !order.split_whitespace().any(|k| k == key) {
                        map.serialize_entry(key, &Record(value))?
                    }
                }
                map.end()
            }
            V::Number(n)
                if n.is_f64()
                    && n.as_f64()
                        .is_some_and(|v| v.fract() == 0. && v.abs() < 9_007_199_254_740_992.) =>
            {
                s.serialize_i64(n.as_f64().unwrap_or_default() as i64)
            }
            v @ (V::Null | V::Bool(_) | V::Number(_) | V::String(_)) => v.serialize(s),
        }
    }
}
pub fn rows(path: PathBuf, data: &V) -> Result {
    fs::write(path, serde_json::to_string_pretty(&Record(data))? + "\n")?;
    Ok(())
}
#[test]
fn score_files_round_trip_byte_for_byte() -> Result {
    let dir = tempfile::tempdir()?;
    let copy = dir.path().join("copy.json");
    for name in [
        "flutter-caret/material",
        "flutter-caret/other",
        "flutter-caret-proof/scores",
        "flutter-caret-proof/layers",
        "flutter-caret-proof/corners",
        "flutter-focus-controls/direct",
        "flutter-focus-controls/scores",
    ] {
        let path = archive(name).with_extension("json");
        rows(copy.clone(), &read(&path)?)?;
        assert!(fs::read(&copy)? == fs::read(&path)?, "{name}");
    }
    Ok(())
}
