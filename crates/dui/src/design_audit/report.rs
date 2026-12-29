//! A finding must identify a measured rectangle in the same verified cell.
use super::{checker, manifest::Config};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Input<'a> {
    version: u8,
    #[serde(flatten)]
    location: &'a Value,
    render_tree: &'a [Value],
    keyboard: &'a Value,
    dismissal: &'a Value,
    design_spec: &'a Value,
}

fn location(report: &Value, cell: &Value, index: usize) -> Value {
    let path = [&cell["path"], &report["path"]]
        .into_iter()
        .find_map(|field| field.as_str().filter(|s| !s.is_empty()))
        .unwrap_or("/");
    let mut location = json!({
        "index": index, "path": path,
        "state": cell["state"], "locale": cell["locale"], "scenario": cell["scenario"],
    });
    if let Some(width) = cell.get("width") {
        location["width"] = width.clone();
    }
    location
}

fn nonempty(value: &Value) -> bool {
    value.as_str().is_some_and(|s| {
        !s.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
            .is_empty()
    })
}

fn matches_observation(finding: &Value, tree: &[Value]) -> bool {
    finding["nodeId"].is_string()
        && tree.iter().any(|node| {
            node["id"] == finding["nodeId"]
                && ["x", "y", "width", "height"].iter().all(|&key| {
                    node["rect"][key].as_f64().is_some_and(|measured| {
                        measured.is_finite() && finding["rect"][key].as_f64() == Some(measured)
                    })
                })
        })
}

pub(super) fn validate(output: &Value, tree: &[Value]) -> Result<(), &'static str> {
    let malformed = "expected findings and optional unverified reasons";
    let findings = output["findings"].as_array().ok_or(malformed)?;
    if let Some(reasons) = output.get("unverified")
        && !reasons
            .as_array()
            .is_some_and(|items| items.iter().all(nonempty))
    {
        return Err(malformed);
    }
    for finding in findings {
        if !nonempty(&finding["rule"])
            || !nonempty(&finding["summary"])
            || !matches!(
                finding["severity"].as_str(),
                Some("info" | "warning" | "error")
            )
            || finding.get("measured").is_none()
            || finding.get("expected").is_none()
            || finding
                .get("specRef")
                .is_some_and(|value| !value.is_string())
            || !matches_observation(finding, tree)
        {
            return Err("invalid finding or missing captured node evidence");
        }
    }
    Ok(())
}

pub(super) fn check(report: &Value, config: &Config) -> Result<Value, String> {
    let cells = report["cells"]
        .as_array()
        .ok_or("expected captured cells in report.json")?;
    let mut findings = Vec::new();
    let mut unverified = Vec::new();
    let mut audited_cells = 0;
    for (index, cell) in cells.iter().enumerate() {
        let location = location(report, cell, index);
        let observation = &cell["observation"];
        let Some(tree) = observation["renderTree"]
            .as_array()
            .filter(|tree| !tree.is_empty() && cell["status"] == "verified")
        else {
            let reason = cell["reason"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("Missing verified render tree");
            unverified.push(json!({"cell": location, "reason": reason}));
            continue;
        };
        let input = Input {
            version: 1,
            location: &location,
            render_tree: tree,
            keyboard: &observation["keyboard"],
            dismissal: &observation["dismissal"],
            design_spec: &config.spec,
        };
        let bytes: Arc<[u8]> = serde_json::to_vec(&input)
            .map_err(|e| e.to_string())?
            .into();
        for plugin in &config.plugins {
            let mut reply = checker::run(&config.root, plugin, bytes.clone(), index)?;
            validate(&reply, tree).map_err(|reason| format!("{}: {reason}", plugin.name))?;
            if let Some(entries) = reply["findings"].as_array_mut() {
                for mut finding in entries.drain(..) {
                    finding["plugin"] = json!(plugin.name);
                    finding["cell"] = location.clone();
                    findings.push(finding);
                }
            }
            if let Some(reasons) = reply["unverified"].as_array() {
                for reason in reasons {
                    unverified
                        .push(json!({"plugin": plugin.name, "cell": location, "reason": reason}));
                }
            }
        }
        audited_cells += 1;
    }
    if cells.is_empty() {
        unverified.push(json!({"reason":"No captured cells"}));
    }
    let status = if !findings.is_empty() {
        "findings"
    } else if !unverified.is_empty() {
        "unverified"
    } else {
        "passed"
    };
    Ok(json!({
        "version": 1, "status": status, "designSpec": config.spec["path"],
        "auditedCells": audited_cells, "findings": findings, "unverified": unverified,
    }))
}
