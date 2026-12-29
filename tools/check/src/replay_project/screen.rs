//! Compare only explicit, unambiguous controls in the versioned model.
//! This is a check of the names, roles and states of these controls, not an
//! accessibility implementation or a claim about the rest of the application.
use super::{COMPONENT, Case, Result, Value, json, list, read};
use std::path::Path;

fn prop<'a>(node: &'a Value, name: &str) -> Option<&'a str> {
    let entry = node.get("props")?.get(name)?;
    (entry["kind"] == "literal")
        .then(|| entry["value"].as_str())
        .flatten()
}

fn collect<'a>(node: &'a Value, nodes: &mut Vec<&'a Value>) {
    if node["kind"] == "element" {
        nodes.push(node);
    }
    if let Some(children) = node["children"].as_array() {
        for child in children {
            collect(child, nodes);
        }
    }
}

fn text(node: &Value) -> Result<String> {
    let mut output = String::new();
    if node["kind"] == "text" {
        for part in list(&node["parts"], "text parts")? {
            if part["kind"] != "literal" {
                return Err("unresolved text".into());
            }
            output.push_str(part["value"].as_str().ok_or("missing literal")?);
        }
    } else if let Some(children) = node["children"].as_array() {
        for child in children {
            output.push_str(&text(child)?);
        }
    }
    Ok(output.trim().to_owned())
}

fn elements(document: &Value) -> Result<Vec<&Value>> {
    let mut roots = list(&document["components"], "components")?
        .iter()
        .filter(|c| c["id"] == COMPONENT);
    let node = roots.next().ok_or("missing document")?;
    if roots.next().is_some() {
        return Err("ambiguous document".into());
    }
    let mut nodes = Vec::new();
    collect(&node["root"], &mut nodes);
    Ok(nodes)
}

fn matching<'a>(nodes: &[&'a Value], test: impl Fn(&Value) -> bool) -> Result<&'a Value> {
    let mut found = nodes.iter().copied().filter(|n| test(n));
    let node = found.next().ok_or("missing control")?;
    if found.next().is_some() {
        return Err("ambiguous control".into());
    }
    Ok(node)
}

fn named<'a>(nodes: &[&'a Value], name: &str, tabs: bool) -> Result<&'a Value> {
    let suffix = format!("-trigger-{name}");
    matching(nodes, |n| {
        prop(n, "id").is_some_and(|id| {
            if tabs {
                id.ends_with(&suffix)
            } else {
                id == name
            }
        })
    })
}

pub(super) fn catalog_result(model: &Value) -> Result<String> {
    status_text(&elements(model)?)
}

fn status_text(nodes: &[&Value]) -> Result<String> {
    let status = named(nodes, "result", false)?;
    if prop(status, "role") != Some("status") {
        return Err("missing catalog status role".into());
    }
    text(status)
}

fn visible(nodes: &[&Value], case: &Case) -> Result<String> {
    if case.tabs() {
        text(matching(nodes, |n| {
            prop(n, "role") == Some("tab") && prop(n, "aria-selected") == Some("true")
        })?)
    } else {
        status_text(nodes)
    }
}

fn number(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "missing CSS pixel value".into())
}

fn geometry(bounds: &Value, reference: &Value) -> Result<([f64; 4], f64)> {
    let b = &reference["border"];
    let rect = [
        number(&bounds["x"])?,
        number(&bounds["y"])?,
        number(&bounds["width"])?,
        number(&bounds["height"])?,
    ];
    let native = [
        number(&b[0])?,
        number(&b[1])?,
        number(&b[4])? - number(&b[0])?,
        number(&b[5])? - number(&b[1])?,
    ];
    if rect[2] <= 0.
        || rect[3] <= 0.
        || native[2] <= 0.
        || native[3] <= 0.
        || bounds["visible"] != true
    {
        return Err("a primary control has no visible geometry".into());
    }
    let delta = rect
        .into_iter()
        .zip(native)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    Ok((rect, delta))
}

fn checked_control<'a>(
    elements: &[&'a Value],
    label: &str,
    case: &Case,
    ax: &Value,
) -> Result<&'a Value> {
    let n = named(elements, label, case.tabs())?;
    let (role, name) = match label {
        "query" => {
            if n["tag"] != "input" {
                return Err("missing query input".into());
            }
            let label = matching(elements, |item| {
                item["tag"] == "label" && prop(item, "for") == Some("query")
            })?;
            ("textbox", text(label)?)
        }
        _ if n["tag"] == "button" => (prop(n, "role").unwrap_or("button"), text(n)?),
        _ => return Err("expected a button".into()),
    };
    if role != ax["role"]
        || name != ax["name"]
        || prop(n, "disabled").is_some() != ax["disabled"]
        || (prop(n, "aria-selected") == Some("true")) != ax["selected"]
    {
        return Err(format!("accessibility evidence differs for {label}").into());
    }
    Ok(n)
}

pub(super) fn earlier(
    case: &Case,
    model: &Value,
    reference: &Value,
    visit: usize,
) -> Result<String> {
    let nodes = elements(model)?;
    let shown = visible(&nodes, case)?;
    if case.text.get(visit) != Some(&shown) {
        return Err(format!("the model shows another state at visit {visit}").into());
    }
    for label in case.labels() {
        checked_control(&nodes, label, case, &reference[label])
            .map_err(|error| format!("visit {visit}: {error}"))?;
    }
    Ok(shown)
}

pub(super) fn check(
    case: &Case,
    dir: &Path,
    native: &[Value],
    tolerance: f64,
    prior: &[Value],
    replay: &Value,
) -> Result<Value> {
    let model = read(dir.join("model.json"))?;
    if model["executedDocument"]["replay"] != *replay {
        return Err("the terminal model does not contain the complete replay".into());
    }
    let boxes = read(dir.join("replay-boxes.json"))?;
    let elements = elements(&model)?;
    let chosen = prior
        .get(case.selected_visit())
        .ok_or("missing selected visit")?;
    let terminal = visible(&elements, case)?;
    if Some(&terminal) != case.text.last() {
        return Err("the terminal model shows another state".into());
    }
    let last = native.last().ok_or("missing final browser state")?;
    let mut positions = vec![];
    let mut differences = vec![];
    for label in case.labels() {
        let ax = &last[label];
        let n = checked_control(&elements, label, case, ax)?;
        let role = &ax["role"];
        let name = &ax["name"];
        let layout = list(&boxes, "layout boxes")?;
        let id = n["id"].as_str().ok_or("missing model element id")?;
        let bounds = layout
            .iter()
            .find(|b| b["id"] == id)
            .ok_or("control was not laid out")?;
        let (rect, max_delta) = geometry(bounds, ax)?;
        let unresolved = bounds
            .get("unresolved")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if max_delta > tolerance || unresolved > 0 {
            differences.push(label);
        }
        positions.push(json!({"control":label,"role":role,"name":name,"box":rect,"maxDelta":max_delta,"unresolved":unresolved}));
    }
    Ok(
        json!({"selected":chosen["text"], "earlierVisits":prior, "terminal":terminal, "controls":positions, "outsideTolerance":differences}),
    )
}
