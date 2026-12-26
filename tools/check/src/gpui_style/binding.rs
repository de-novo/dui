//! Identify a converted declaration by its node, winning value and exact source span.
use super::{Result, digest};
use serde_json::{Value, json};

const FRAME: &str = "/components/0/root/children/0/children/0";

pub(super) fn remove_order(mut model: Value, source: &[u8], node: &str) -> Result<Value> {
    if model["schemaVersion"] != 1
        || model["files"][0]["path"] != "style.json"
        || model["files"][0]["sha256"] != digest(source)
    {
        return Err("stale GPUI Style model or source".into());
    }
    let (pointer, child, right) = if node == "reverse" {
        ("/components/0/root/children/0", "amber", 7)
    } else {
        (FRAME, "inside", 12)
    };
    let frame = model.pointer_mut(pointer).ok_or("no overlap frame")?;
    if frame["id"] != node || frame["children"][0]["id"] != child {
        return Err("unexpected overlap hierarchy".into());
    }
    let style = frame["style"].as_array_mut().ok_or("no frame style")?;
    let mut matches = style
        .iter()
        .enumerate()
        .filter(|(_, d)| d["property"] == "foregroundLayers");
    let (index, decl) = matches.next().ok_or("missing foreground order")?;
    if matches.next().is_some() || decl["value"] != json!({"kind":"keyword","value":"border"}) {
        return Err("expected one foregroundLayers=border".into());
    }
    let from = &decl["from"];
    let loc = &from["location"];
    let start = usize::try_from(loc["start"].as_u64().ok_or("missing start")?)?;
    let end = usize::try_from(loc["end"].as_u64().ok_or("missing end")?)?;
    let text = source.get(start..end).ok_or("bad source span")?;
    let fact: Value = serde_json::from_slice(text)?;
    if loc["file"] != "style.json"
        || from["text"] != std::str::from_utf8(text)?
        || fact["node"] != node
        || fact["platform"] != "GPUI"
        || fact["path"] != "Style.border_widths"
        || fact["value"]["right"] != json!({"unit":"px","value":right})
        || !style.iter().any(|d| {
            d["property"] == "borderRightWidth"
                && d["from"] == *from
                && d["value"] == json!({"kind":"length","value":right,"unit":"px"})
        })
    {
        return Err("foreground order is not bound to the frame's GPUI border widths".into());
    }
    style.remove(index);
    Ok(model)
}

pub(super) fn geometry(bounds: &Value, base: &Value, control: &Value) -> Result {
    let frames = bounds.as_object().ok_or("missing native bounds")?;
    let snapped = base["snapped"]
        .as_array()
        .ok_or("missing prepaint coordinates")?;
    if frames.is_empty()
        || snapped.len() != frames.len()
        || base["boxes"]
            .as_array()
            .is_none_or(|b| b.len() != frames.len())
        || base["snapped"] != control["snapped"]
        || base["boxes"] != control["boxes"]
    {
        return Err("order must not change layout or prepaint bounds".into());
    }
    for (id, rect) in frames {
        let b = snapped
            .iter()
            .find(|b| b["id"] == *id)
            .ok_or("missing snapped node")?;
        if *rect != json!([b["x"], b["y"], b["width"], b["height"]]) {
            return Err(format!("snapped bounds differ for {id}").into());
        }
    }
    for report in [base, control] {
        if report.get("error").is_some()
            || ["open", "unresolved", "unrenderable"]
                .iter()
                .any(|key| report[*key] != json!([]))
        {
            return Err("incomplete border control".into());
        }
    }
    Ok(())
}
