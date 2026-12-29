//! Edit two views of one native session. An edit counts as verified only with its own
//! accessibility evidence, and neither view may change with the other.
use crate::{Dui, Result, ensure, expect, field, list, png, text, utf8};
use serde_json::{Value, json};
use std::{path::Path, time::Instant};

const EDITS: usize = 30;

fn cli(dui: &dyn Dui, request: &Value) -> Result<Value> {
    let (code, body) = dui.json(&["live", &request.to_string()], &[])?;
    ensure(code == 0, || {
        format!("Live {} failed ({code}): {body}", request["op"])
    })?;
    Ok(body)
}

fn mcp(dui: &dyn Dui, request: &Value) -> Result<Value> {
    let call = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "live", "arguments": request },
    });
    let output = dui.call(&["mcp"], &[], &format!("{call}\n"))?;
    ensure(output.code == 0, || {
        format!("MCP exited {}: {}", output.code, output.stderr)
    })?;
    let reply: Value = serde_json::from_str(output.stdout.trim())?;
    let body = text(&reply, "result.content.0.text")?;
    expect(&reply, "result.isError", false)?;
    Ok(serde_json::from_str(body)?)
}

/// One open session and the revision its next edit must name.
struct Session<'a> {
    dui: &'a dyn Dui,
    id: String,
    cell: Value,
    revision: Value,
}

impl Session<'_> {
    fn request(&self, op: &str, fields: Value) -> Value {
        let mut request = json!({ "op": op, "session": self.id, "cell": self.cell });
        if let (Value::Object(request), Value::Object(fields)) = (&mut request, fields) {
            request.extend(fields);
        }
        request
    }

    fn inspect(&self) -> Result<Value> {
        cli(self.dui, &self.request("inspect", json!({})))
    }

    /// Change one slot. `change` holds its new value, if any, and the expected evidence.
    fn edit(&self, op: &str, [instance, slot]: [&str; 2], id: &str, change: Value) -> Value {
        let mut request = self.request(op, change);
        request["instance"] = instance.into();
        request["slot"] = slot.into();
        request["expectedRevision"] = self.revision.clone();
        request["requestId"] = id.into();
        request
    }

    fn accept(&mut self, body: &Value, status: &str, value: impl Into<Value>) -> Result {
        expect(body, "status", status)?;
        expect(body, "observedValue", value)?;
        self.revision = body["revision"].clone();
        Ok(())
    }
}

/// The recorded value of the `enabled` switch of one view.
fn enabled(inspected: &Value, instance: &str, expected: bool) -> Result {
    let control = list(inspected, "controls")?
        .iter()
        .find(|item| item["instance"] == instance && item["slot"] == "enabled")
        .ok_or_else(|| format!("No enabled control for {instance}: {inspected}"))?;
    expect(control, "value", expected)
        .map_err(|error| format!("View {instance} must keep its own state. {error}").into())
}

fn count(value: &Value, path: &str) -> Result<i64> {
    let found = field(value, path).as_i64();
    found.ok_or_else(|| format!("Expected a count in {path}: {value}").into())
}

fn rounded(ms: f64) -> f64 {
    (ms * 1000.0).round() / 1000.0
}

pub fn percentile(sorted: &[f64], share: f64) -> f64 {
    let rank = (sorted.len() as f64 * share).ceil() as usize;
    let index = rank.saturating_sub(1).min(sorted.len().saturating_sub(1));
    sorted.get(index).copied().map_or(0.0, rounded)
}

fn edits(session: &mut Session) -> Result<Value> {
    let dui = session.dui;
    let inspected = session.inspect()?;
    ensure(
        inspected == mcp(dui, &session.request("inspect", json!({})))?,
        || "The CLI and MCP report different controls".into(),
    )?;
    let controls = list(&inspected, "controls")?.len();
    ensure(controls == 4, || {
        format!("Expected 4 controls, got {controls}")
    })?;
    enabled(&inspected, "primary", false)?;
    enabled(&inspected, "secondary", false)?;

    let primary = ["primary", "enabled"];
    let on = json!({ "value": true, "expect": { "label": "Primary alerts", "checked": true } });
    let first = session.edit("set", primary, "edit-primary-enabled-1", on);
    let body = mcp(dui, &first)?;
    session.accept(&body, "verified", true)?;
    expect(&body, "revision", 1)?;
    // The same request again replays its recorded outcome. It is not a second edit.
    expect(&cli(dui, &first)?, "revision", 1)?;
    let after = session.inspect()?;
    enabled(&after, "primary", true)?;
    enabled(&after, "secondary", false)?;

    let on = json!({ "value": true, "expect": { "label": "Secondary alerts", "checked": true } });
    let other = ["secondary", "enabled"];
    let body = cli(
        dui,
        &session.edit("set", other, "edit-secondary-enabled-1", on),
    )?;
    session.accept(&body, "verified", true)?;
    let off = json!({ "expect": { "label": "Primary alerts", "checked": false } });
    let body = cli(
        dui,
        &session.edit("reset", primary, "reset-primary-enabled-1", off),
    )?;
    session.accept(&body, "verified", false)?;
    let after = session.inspect()?;
    enabled(&after, "primary", false)?;
    enabled(&after, "secondary", true)?;

    let density = ["primary", "density"];
    let silent = json!({ "value": "expanded" });
    let missing = cli(
        dui,
        &session.edit("set", density, "edit-missing-evidence", silent),
    )?;
    session.accept(&missing, "unverified", "expanded")?;
    expect(&missing, "reason", "missing-semantic-evidence")?;
    let wrong = json!({ "value": "compact", "expect": { "label": "Primary density: expanded" } });
    let mismatch = cli(
        dui,
        &session.edit("set", density, "edit-mismatch-evidence", wrong),
    )?;
    session.accept(&mismatch, "unverified", "compact")?;
    expect(&mismatch, "reason", "semantic-mismatch")?;

    let mut samples = Vec::new();
    let mut last = mismatch.clone();
    for index in 0..EDITS {
        let value = index % 2 == 0;
        let change =
            json!({ "value": value, "expect": { "label": "Primary alerts", "checked": value } });
        last = cli(
            dui,
            &session.edit("set", primary, &format!("bench-{index}"), change),
        )?;
        session.accept(&last, "verified", value)?;
        let elapsed = last["elapsedMs"].as_f64();
        samples.push(elapsed.ok_or_else(|| format!("No edit time: {last}"))?);
    }
    let mut warm = json!({});
    for name in ["hostBuilds", "nativeLaunches"] {
        let path = format!("launches.{name}");
        let delta = count(&last, &path)? - count(&mismatch, &path)?;
        ensure(delta == 0, || {
            format!("Expected no {name} during warm edits, got {delta}")
        })?;
        warm[name] = delta.into();
    }

    let save = json!({ "expectedRevision": session.revision, "requestId": "gpui-save-1" });
    let saved = cli(dui, &session.request("save", save))?;
    expect(&saved, "status", "verified")?;
    png(&Path::new(text(&saved, "output")?).join(text(&saved, "image")?))?;

    samples.sort_by(f64::total_cmp);
    Ok(json!({
        "samples": samples.len(),
        "p50Ms": percentile(&samples, 0.5),
        "p95Ms": percentile(&samples, 0.95),
        "warmDelta": warm,
        "secondInstanceRetainedState": true,
        "missingSemanticEvidenceReason": missing["reason"],
        "mismatchSemanticEvidenceReason": mismatch["reason"],
        "savedStatus": saved["status"],
    }))
}

pub fn check(dui: &dyn Dui, fixture: &Path) -> Result<Value> {
    let manifest = fixture.join("dui.json");
    let (project, manifest) = (utf8(fixture)?, utf8(&manifest)?);
    let (code, captured) = dui.json(&["run", project, manifest], &[])?;
    ensure(code == 0, || {
        format!("GPUI run failed ({code}): {captured}")
    })?;
    let base = list(&captured, "cells")?
        .iter()
        .find(|cell| cell["scenario"] == "compact-disabled")
        .ok_or("The compact-disabled cell is missing")?;
    let cell = json!({ "state": base["state"], "width": base["width"] });

    let start = Instant::now();
    let opened = cli(
        dui,
        &json!({
            "op": "open",
            "project": project,
            "manifest": manifest,
            "run": captured["output"],
            "cell": cell,
            "requestId": "gpui-open-1",
        }),
    )?;
    let cold = rounded(start.elapsed().as_secs_f64() * 1000.0);
    let mut session = Session {
        dui,
        id: text(&opened, "session")?.into(),
        cell,
        revision: opened["revision"].clone(),
    };
    let result = expect(&opened, "revision", 0)
        .and_then(|()| expect(&opened, "launches.browserLaunches", 0))
        .and_then(|()| expect(&opened, "launches.nativeLaunches", 1))
        .and_then(|()| edits(&mut session));
    // Also after a failure: the native session would outlive this check.
    let closed = dui.json(
        &[
            "live",
            &json!({ "op": "close", "session": session.id }).to_string(),
        ],
        &[],
    );
    let mut summary = result?;
    closed?;
    summary["fixture"] = "fixtures/gpui-kit".into();
    if let Some(environment) = opened.get("environment") {
        summary["environment"] = environment.clone();
    }
    summary["coldOpenMs"] = cold.into();
    summary["coldLaunches"] = opened["launches"].clone();
    Ok(summary)
}
