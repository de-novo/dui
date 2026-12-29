//! Opt-in CLI/MCP parity and live Chrome checks against the replay project.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod benchmark;
mod fixture;
mod live;

use fixture::{Fixture, Transport};
use serde_json::{Value, json};
use std::{error::Error, fs};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result {
    let fixture = Fixture::prepare()?;
    let original = fs::read(fixture.capture.join("report.json"))?;
    let report: Value = serde_json::from_slice(&original)?;
    let cell = &report["cells"][0];
    if !cell["observation"]["instances"].is_object() {
        return Err(format!("missing captured instances: {cell}").into());
    }
    let base = json!({"state":cell["state"], "width":cell["width"]});
    check_capture(&fixture, &base)?;
    let opening = json!({
        "op":"open", "project":fixture.project, "manifest":fixture.project.join("dui.json"),
        "run":fixture.capture, "cell":base, "requestId":"first-open"
    });
    let mut session = live::Session::open(&fixture, &opening, Transport::Cli)?;
    session.check_edits(&opening, &original)?;
    session.close()?;
    session.call(
        json!({"op":"inspect"}),
        Transport::Cli,
        Some("session-expired"),
    )?;
    benchmark::reopen(&fixture, opening, &session.id)?;
    println!(
        "Live CLI/MCP edits: boolean and enum set/reset, independent visible text, revision replay, cleanup and fresh reopen passed."
    );
    println!(
        "CLI and MCP agree on two Menu instances, boolean and enum values, and read-only state."
    );
    Ok(())
}

fn controls(body: &Value) -> Result<&[Value]> {
    Ok(body["controls"].as_array().ok_or("expected controls")?)
}

fn find<'a>(
    items: &'a [Value],
    label: &str,
    matches: impl Fn(&Value) -> bool,
) -> Result<&'a Value> {
    items
        .iter()
        .find(|c| c["label"] == label && matches(c))
        .ok_or_else(|| format!("missing {label} control in {items:?}").into())
}

fn check_capture(fixture: &Fixture, base: &Value) -> Result {
    let inspect = |extra: Value, reason: Option<&str>| -> Result<Value> {
        let mut selection = base.clone();
        for (field, value) in extra.as_object().ok_or("expected selection")? {
            selection[field] = value.clone();
        }
        let args = json!({"directory":fixture.capture,"selection":selection});
        let cli = fixture.call("inspect", &args, Transport::Cli, reason)?;
        assert_eq!(fixture.call("inspect", &args, Transport::Mcp, reason)?, cli);
        Ok(cli)
    };
    let captured = inspect(json!({}), None)?;
    let items = controls(&captured)?;
    let instances = items
        .iter()
        .map(|c| c["instance"].as_str().ok_or("missing instance"))
        .collect::<std::result::Result<std::collections::BTreeSet<_>, _>>()?;
    assert_eq!(instances.len(), 2);
    let menus = items
        .iter()
        .filter(|c| c["label"] == "open")
        .collect::<Vec<_>>();
    assert_eq!(menus.len(), 2);
    assert_ne!(menus[0]["instance"], menus[1]["instance"]);
    assert_ne!(menus[0]["value"], menus[1]["value"]);
    for menu in &menus {
        assert_eq!(menu["owner"], "Menu");
        assert_eq!(menu["source"]["file"], "main.tsx");
        assert_eq!(menu["type"], "boolean");
        let opposite = !menu["value"].as_bool().ok_or("invalid open value")?;
        let selected = inspect(
            json!({"slot":menu["slot"],"instance":menu["instance"],"value":opposite}),
            None,
        )?;
        assert_eq!(controls(&selected)?, std::slice::from_ref(*menu));
    }
    inspect(json!({"slot":menus[0]["slot"]}), Some("ambiguous-instance"))?;
    let mode = find(items, "mode", |_| true)?;
    for (value, reason) in [("edit", None), ("invalid", Some("invalid-value"))] {
        inspect(
            json!({"slot":mode["slot"],"instance":mode["instance"],"value":value}),
            reason,
        )?;
    }
    let metadata = find(items, "metadata", |_| true)?;
    assert_eq!(metadata["editable"], false);
    inspect(
        json!({"slot":metadata["slot"],"instance":metadata["instance"],"value":null}),
        Some("read-only"),
    )?;
    assert_eq!(controls(&inspect(json!({}), None)?)?, items);
    Ok(())
}
