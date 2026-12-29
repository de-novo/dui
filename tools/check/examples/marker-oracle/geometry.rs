//! Decode Chrome's indexed DOM snapshot. A marker can span multiple layout rows.
use crate::{Result, number};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn index(v: &Value) -> Result<usize> {
    Ok(v.as_u64().ok_or("invalid snapshot index")?.try_into()?)
}

// JavaScript Math.round resolves ties toward positive infinity.
pub fn rounded(v: f64) -> Value {
    let scaled = v * 1_000_000.0;
    let lower = scaled.floor();
    let n = if scaled - lower >= 0.5 {
        lower + 1.0
    } else {
        lower
    };
    let value = n / 1_000_000.0;
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

pub fn markers(snapshot: &Value) -> Result<BTreeMap<String, Value>> {
    let mut rows = BTreeMap::new();
    let strings = &snapshot["strings"];
    let doc = &snapshot["documents"][0];
    let nodes = &doc["nodes"];
    let layout = &doc["layout"];
    let indices = layout["nodeIndex"]
        .as_array()
        .ok_or("missing snapshot layout")?;
    for (i, node) in indices.iter().enumerate() {
        let node = index(node)?;
        if strings[index(&nodes["nodeName"][node])?] != "::marker" {
            continue;
        }
        let parent = index(&nodes["parentIndex"][node])?;
        let Some(attrs) = nodes["attributes"][parent].as_array() else {
            continue;
        };
        let mut id = "";
        let (pairs, remainder) = attrs.as_chunks::<2>();
        if !remainder.is_empty() {
            return Err("incomplete snapshot attribute".into());
        }
        for pair in pairs {
            if strings[index(&pair[0])?] == "id" {
                id = strings[index(&pair[1])?]
                    .as_str()
                    .ok_or("invalid marker parent id")?;
            }
        }
        if id.is_empty() {
            continue;
        }
        let row = rows
            .entry(id.to_owned())
            .or_insert_with(|| json!({"bounds":layout["bounds"][i]}));
        if row.get("text").is_none()
            && let Some(key) = layout["text"][i].as_u64()
            && let Some(text) = strings[usize::try_from(key)?]
                .as_str()
                .filter(|s| !s.is_empty())
        {
            row["text"] = json!(text);
        }
    }
    Ok(rows)
}

fn rect(raw: &Value, x: f64, y: f64) -> Result<Value> {
    Ok(
        json!({"x":rounded(number(&raw["x"])?-x),"y":rounded(number(&raw["y"])?-y),
        "width":rounded(number(&raw["width"])?),"height":rounded(number(&raw["height"])?)}),
    )
}

pub fn case(id: &str, dom: &Value, marker: Option<&Value>) -> Result<Value> {
    let item = &dom[0];
    let x = number(&item["x"])?;
    let y = number(&item["y"])?;
    let frame = rect(item, 0.0, 0.0)?;
    let mut relative = Value::Null;
    if let Some(row) = marker {
        let mut bounds = json!({});
        for (i, key) in ["x", "y", "width", "height"].into_iter().enumerate() {
            bounds[key] = rounded(number(&row["bounds"][i])?);
        }
        relative = rect(&bounds, number(&frame["x"])?, number(&frame["y"])?)?;
        if let Some(text) = row.get("text") {
            relative["text"] = text.clone();
        }
    }
    Ok(json!({"id":id,"item":frame,"content":rect(&dom[1],x,y)?,
        "firstLineBaseline":rounded(number(&dom[2])?-y),"marker":relative}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn readings() -> Value {
        json!([{"x":48,"y":20,"width":272,"height":18},{"x":49.5,"y":21,"width":20,"height":16},34])
    }
    #[test]
    fn keeps_first_bounds_and_first_nonempty_text() -> Result {
        let snapshot = json!({"strings":["LI","::marker","id","case","1. ","ignored"],
            "documents":[{"nodes":{"nodeName":[0,1],"parentIndex":[-1,0],"attributes":[[2,3],[]]},
            "layout":{"nodeIndex":[0,1,1,1],"bounds":[[],[32,22,12,15],[40,30,0,0],[]],"text":[-1,-1,4,5]}}]});
        let rows = markers(&snapshot)?;
        let result = case("case", &readings(), rows.get("case"))?;
        assert_eq!(
            result["marker"],
            json!({"x":-16,"y":2,"width":12,"height":15,"text":"1. "})
        );
        assert_eq!(
            result["content"],
            json!({"x":1.5,"y":1,"width":20,"height":16})
        );
        assert_eq!(result["firstLineBaseline"], 14);
        Ok(())
    }
    #[test]
    fn missing_marker_is_null_but_incomplete_measurements_fail() -> Result {
        assert_eq!(case("none", &readings(), None)?["marker"], Value::Null);
        assert!(case("bad", &readings(), Some(&json!({"bounds":[1]}))).is_err());
        assert!(markers(&json!({})).is_err());
        assert!(case("bad", &json!([]), None).is_err());
        Ok(())
    }
    #[test]
    fn rounds_signed_half_units_like_the_reference() {
        assert_eq!(rounded(-0.0000005), 0);
        assert_eq!(rounded(-0.0000015), json!(-0.000001));
        assert_eq!(rounded(0.0000015), json!(0.000002));
    }
}
