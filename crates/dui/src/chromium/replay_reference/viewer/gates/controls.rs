//! Read native control values, geometry and names through DevTools.
use super::super::open::surface::{inside, property};
use super::{Reference, Result, Value, json};

fn object(page: &mut Reference<'_>, id: u64) -> Result<Value> {
    let mut reply = page.call("DOM.resolveNode", json!({"nodeId":id}))?;
    Ok(reply["object"].take())
}

fn nodes(page: &mut Reference<'_>, selector: &str) -> Result<Vec<u64>> {
    let root = page.call("DOM.getDocument", json!({"depth":0}))?;
    let mut reply = page.call(
        "DOM.querySelectorAll",
        json!({"nodeId":root["root"]["nodeId"],"selector":selector}),
    )?;
    Ok(serde_json::from_value(reply["nodeIds"].take())?)
}

fn attributes(page: &mut Reference<'_>, id: u64) -> Result<Vec<String>> {
    let mut reply = page.call("DOM.getAttributes", json!({"nodeId":id}))?;
    Ok(serde_json::from_value(reply["attributes"].take())?)
}

fn attribute<'a>(attrs: &'a [String], name: &str) -> Option<&'a str> {
    attrs
        .as_chunks::<2>()
        .0
        .iter()
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
}

pub(super) fn attr(page: &mut Reference<'_>, selector: &str, name: &str) -> Result<Option<String>> {
    let id = page.node(selector)?;
    Ok(attribute(&attributes(page, id)?, name).map(str::to_owned))
}

pub(super) fn value(page: &mut Reference<'_>, selector: &str, name: &str) -> Result<Value> {
    let id = page.node(selector)?;
    let obj = object(page, id)?;
    Ok(property(page, &obj, name)?["value"].take())
}

pub(super) fn focus(page: &mut Reference<'_>, selector: &str) -> Result<()> {
    let id = page.node(selector)?;
    page.call("DOM.focus", json!({"nodeId":id}))?;
    Ok(())
}

pub(super) fn active(page: &mut Reference<'_>) -> Result<String> {
    let mut root = page.call("DOM.getDocument", json!({"depth":0}))?;
    let doc = object(page, serde_json::from_value(root["root"]["nodeId"].take())?)?;
    let active = property(page, &doc, "activeElement")?;
    for field in ["id", "tagName"] {
        let next = property(page, &active, field)?;
        if let Some(value) = next["value"].as_str().filter(|s| !s.is_empty()) {
            return Ok(value.to_owned());
        }
    }
    Err("no active control".into())
}

pub(super) fn check_names(page: &mut Reference<'_>) -> Result<Value> {
    let status = value(page, "#status", "textContent")?;
    let live = attr(page, "#status", "aria-live")?;
    let role = attr(page, "#status", "role")?;
    let hidden = attr(page, "#composer", "hidden")?.is_some();
    if live.as_deref() != Some("polite")
        || role.as_deref() != Some("status")
        || !hidden
        || !status.as_str().is_some_and(|s| s.contains("diff"))
    {
        return Err(format!("invalid static announcement or composer: {status}").into());
    }
    let ids = nodes(
        page,
        ":is(button,input,select):not([hidden],[hidden] *), textarea, canvas",
    )?;
    if ids.is_empty() {
        return Err("no viewer controls".into());
    }
    for id in ids {
        let attrs = attributes(page, id)?;
        if attribute(&attrs, "aria-label").is_some_and(|s| !s.trim().is_empty()) {
            continue;
        }
        let tree = page.call(
            "Accessibility.getPartialAXTree",
            json!({"nodeId":id,"fetchRelatives":false}),
        )?;
        if !tree["nodes"][0]["name"]["value"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
        {
            return Err(format!("unnamed control: {attrs:?}").into());
        }
    }
    Ok(json!({"unnamed":[],"live":live,"role":role,"status":status,"composerHidden":hidden}))
}

// Even a valid border quad can sit underneath another control or outside
// an ancestor's clipping rectangle. Test each straight edge as well as the
// center and the insets inside the rounded corners.
fn hit_points(quad: &Value) -> Result<[(i64, i64); 9]> {
    let edge = |n: usize| quad[n].as_f64().ok_or("missing control edge");
    let inset = |start: f64, end: f64| -> Result<[i64; 3]> {
        if end - start < 2. {
            return Err("control has no usable area".into());
        }
        let margin = 4.0_f64.min((end - start) / 3.);
        Ok([
            (start + margin).round() as i64,
            ((start + end) / 2.).floor() as i64,
            (end - margin).floor() as i64,
        ])
    };
    let [left, x, right] = inset(edge(0)?, edge(2)?)?;
    let [top, y, bottom] = inset(edge(1)?, edge(7)?)?;
    Ok([
        (x, y),
        (left, top),
        (right, top),
        (left, bottom),
        (right, bottom),
        (edge(0)?.round() as i64, y),
        (edge(2)?.round() as i64 - 1, y),
        (x, edge(1)?.round() as i64),
        (x, edge(7)?.round() as i64 - 1),
    ])
}

// Read style values already computed for this frame. Enabling the CSS
// debugger would request the live host's uncached resources again.
fn visible_style(snapshot: &Value, backend: u64) -> bool {
    let doc = &snapshot["documents"][0];
    let Some(nodes) = doc["nodes"]["backendNodeId"].as_array() else {
        return false;
    };
    let Some(index) = nodes.iter().position(|v| v == backend) else {
        return false;
    };
    let Some(layout) = doc["layout"]["nodeIndex"].as_array() else {
        return false;
    };
    // Parent opacity multiplies the composited result without changing a
    // child's computed opacity or hit testing. Visibility can be overridden.
    let mut current = index;
    while current != 0 {
        if let Some(row) = layout.iter().position(|v| v == current) {
            let props = &doc["layout"]["styles"][row];
            let value = |field: usize| {
                props[field]
                    .as_u64()
                    .and_then(|i| snapshot["strings"][i as usize].as_str())
            };
            if (current == index && value(0) != Some("visible"))
                || !value(1)
                    .and_then(|s| s.parse::<f64>().ok())
                    .is_some_and(|x| x > 0.)
            {
                return false;
            }
        } else if current == index {
            return false;
        }
        let Some(parent) = doc["nodes"]["parentIndex"][current].as_u64() else {
            return false;
        };
        if parent >= current as u64 {
            return false;
        }
        current = parent as usize;
    }
    index > 0
}

#[test]
fn a_layout_box_does_not_guarantee_a_visible_control() {
    let mut snapshot = json!({
        "documents":[{
            "nodes":{"backendNodeId":[79,80,81,82,83,84], "parentIndex":[-1,0,0,0,0,2]},
            "layout":{"nodeIndex":[3,1,2,5], "styles":[[0,2],[1,2],[0,3],[0,2]]}
        }],
        "strings":["visible","hidden","1","0"]
    });
    assert!(visible_style(&snapshot, 82));
    for missing in [80, 81, 83, 84, 88] {
        assert!(!visible_style(&snapshot, missing));
    }
    snapshot["documents"][0]["nodes"]["parentIndex"][5] = json!(1);
    assert!(visible_style(&snapshot, 84));
    snapshot["documents"][0]["nodes"]["parentIndex"][5] = json!(5);
    assert!(!visible_style(&snapshot, 84));
}

fn visible(
    page: &mut Reference<'_>,
    node: u64,
    id: &str,
    quad: &Value,
    snapshot: &Value,
) -> Result<()> {
    let owner = page.call("DOM.describeNode", json!({"nodeId":node,"depth":1}))?;
    let element = &owner["node"];
    let backend = element["backendNodeId"]
        .as_u64()
        .ok_or("missing backend node")?;
    if !visible_style(snapshot, backend) {
        return Err(format!("hidden control {id}").into());
    }
    for (x, y) in hit_points(quad)? {
        let hit = page.call(
            "DOM.getNodeForLocation",
            json!({"x":x,"y":y,"includeUserAgentShadowDOM":false}),
        )?;
        let found = hit["backendNodeId"]
            .as_u64()
            .ok_or("control did not receive a hit")?;
        if found != backend
            && !element["children"]
                .as_array()
                .is_some_and(|list| list.iter().any(|v| v["backendNodeId"] == found))
        {
            return Err(format!("control {id} clipped or covered at {x},{y}").into());
        }
    }
    Ok(())
}

#[test]
fn control_hit_points_include_both_edges_and_the_center() -> Result<()> {
    let points = hit_points(&json!([9.5, 4., 49.5, 4., 49.5, 28., 9.5, 28.]))?;
    assert_eq!(
        points,
        [
            (29, 16),
            (14, 8),
            (45, 8),
            (14, 24),
            (45, 24),
            (10, 16),
            (49, 16),
            (29, 4),
            (29, 27)
        ]
    );
    assert!(hit_points(&json!([0, 0, 0, 0, 0, 8, 0, 8])).is_err());
    Ok(())
}

pub(super) fn layout(page: &mut Reference<'_>, width: u32, height: u32) -> Result<Value> {
    let canvases = nodes(page, "canvas")?.len();
    if canvases != 1 {
        return Err(format!("{canvases} viewer canvases").into());
    }
    let snapshot = page.call(
        "DOMSnapshot.captureSnapshot",
        json!({"computedStyles":["visibility","opacity"]}),
    )?;
    let mut controls = Vec::new();
    let selector = ":is(#tools > *, #selection > *, #composer button, #composer input, #composer select, #reload):not([hidden], [hidden] *)";
    for node in nodes(page, selector)? {
        let attrs = attributes(page, node)?;
        let id = attribute(&attrs, "id").ok_or("unnamed control")?;
        let bounds = page.call("DOM.getBoxModel", json!({"nodeId":node}))?;
        if !inside(&bounds["model"]["border"], width, height) {
            return Err(format!("clipped control {id}").into());
        }
        visible(page, node, id, &bounds["model"]["border"], &snapshot)?;
        controls.push(id.to_owned());
    }
    for id in ["find", "viewport", "theme", "comment", "send", "reload"] {
        if !controls.iter().any(|s| s == id) {
            return Err(format!("missing live control {id}").into());
        }
    }
    Ok(json!({"overflow":0,"canvases":canvases,"controls":controls}))
}
