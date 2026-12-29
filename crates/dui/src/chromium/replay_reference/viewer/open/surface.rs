//! Inspect live objects and CSS boxes through the browser protocol.
use super::{Reference, Result, Value, json};

pub(in super::super) fn inside(quad: &Value, width: u32, height: u32) -> bool {
    let Some(points) = quad.as_array().filter(|v| v.len() == 8) else {
        return false;
    };
    if points.iter().enumerate().any(|(i, p)| {
        let limit = if i % 2 == 0 { width } else { height };
        p.as_f64().is_none_or(|x| x < 0.0 || x > f64::from(limit))
    }) {
        return false;
    }
    points[0].as_f64() != points[2].as_f64() && points[1].as_f64() != points[7].as_f64()
}

pub(in super::super) fn property(
    page: &mut Reference<'_>,
    object: &Value,
    name: &str,
) -> Result<Value> {
    let id = object["objectId"]
        .as_str()
        .ok_or("missing browser object")?;
    let props = page.call(
        "Runtime.getProperties",
        json!({"objectId":id,"ownProperties":false,"generatePreview":false}),
    )?;
    for group in ["result", "internalProperties"] {
        if let Some(entry) = props[group]
            .as_array()
            .and_then(|items| items.iter().find(|p| p["name"] == name))
        {
            if entry["value"].is_null() {
                return Err(format!("no materialized value for {name}").into());
            }
            return Ok(entry["value"].clone());
        }
    }
    Err(format!("missing {name} on {}", object["className"]).into())
}

pub(in super::super) fn memories(page: &mut Reference<'_>) -> Result<(usize, u64)> {
    let document = page.call("DOM.getDocument", json!({"depth":0}))?;
    let node = page.call(
        "DOM.resolveNode",
        json!({"nodeId":document["root"]["nodeId"]}),
    )?;
    let mut object = node["object"].clone();
    for name in ["defaultView", "WebAssembly", "Memory", "prototype"] {
        object = property(page, &object, name)?;
    }
    let instances = page.call(
        "Runtime.queryObjects",
        json!({"prototypeObjectId":object["objectId"]}),
    )?;
    let list = page.call(
        "Runtime.getProperties",
        json!({"objectId":instances["objects"]["objectId"],"ownProperties":true}),
    )?;
    let mut seen = 0;
    let mut first_bytes = 0;
    for entry in list["result"].as_array().ok_or("missing memory list")? {
        if entry["name"]
            .as_str()
            .is_some_and(|s| s.parse::<usize>().is_ok())
        {
            let buffer = property(page, &entry["value"], "buffer")?;
            if buffer["className"] != "ArrayBuffer" {
                return Err(format!(
                    "expected a nonshared memory buffer, got {}",
                    buffer["className"]
                )
                .into());
            }
            if seen == 0 {
                first_bytes = property(page, &buffer, "byteLength")?["value"]
                    .as_u64()
                    .filter(|&b| b > 0)
                    .ok_or("missing Wasm memory size")?;
            }
            seen += 1;
        }
    }
    if seen == 0 {
        return Err("missing WebAssembly memory".into());
    }
    Ok((seen, first_bytes))
}

pub(in super::super) fn bounds(page: &mut Reference<'_>, width: u32, height: u32) -> Result<()> {
    let metrics = page.call("Page.getLayoutMetrics", json!({}))?;
    let viewport = &metrics["cssLayoutViewport"];
    if viewport["clientWidth"].as_f64() != Some(width.into())
        || viewport["clientHeight"].as_f64() != Some(height.into())
        || metrics["cssContentSize"]["width"].as_f64() != Some(width.into())
    {
        return Err(format!("unexpected size or overflow: {metrics}").into());
    }
    let canvas = page.node("canvas")?;
    let attrs = page.call("DOM.getAttributes", json!({"nodeId":canvas}))?;
    for field in ["width", "height"] {
        if !attrs["attributes"].as_array().is_some_and(|list| {
            list.as_chunks::<2>().0.iter().any(|p| {
                p[0] == field
                    && p[1]
                        .as_str()
                        .is_some_and(|s| s.parse::<u32>().is_ok_and(|v| v > 0))
            })
        }) {
            return Err(format!("missing canvas {field}").into());
        }
    }
    let document = page.call("DOM.getDocument", json!({"depth":0}))?;
    let root = &document["root"]["nodeId"];
    let controls = page.call(
        "DOM.querySelectorAll",
        json!({
            "nodeId":root,"selector":"#tools > *, #selection:not([hidden]) > *"
        }),
    )?;
    let ids = controls["nodeIds"]
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("missing controls")?;
    for id in ids {
        let bounds = page.call("DOM.getBoxModel", json!({"nodeId":id}))?;
        if !inside(&bounds["model"]["border"], width, height) {
            return Err(format!(
                "empty or clipped control {id}: {}",
                bounds["model"]["border"]
            )
            .into());
        }
    }
    Ok(())
}

#[test]
fn controls_must_have_an_area_and_fit_in_the_viewport() {
    let good = json!([1, 2, 390, 2, 390, 844, 1, 844]);
    assert!(inside(&good, 390, 844));
    assert!(!inside(&good, 389, 844));
    assert!(!inside(&good, 390, 843));
    assert!(!inside(&json!([0, 1, 0, 1, 0, 3, 0, 3]), 390, 844));
    assert!(!inside(&json!([-1, 1, 8, 1, 8, 3, -1, 3]), 390, 844));
    assert!(!inside(&json!([0, 1]), 390, 844));
}
