use crate::{Dui, Output, Result, capture, live, png};
use serde_json::{Value, json};
use std::{cell::RefCell, fs, path::Path};
use tempfile::TempDir;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Which answer to break: the call it belongs to, where in it, and the wrong value.
/// A null value removes the field.
#[derive(Clone)]
struct Break {
    call: &'static str,
    path: &'static str,
    value: Value,
}

/// A session that follows the documented protocol, without a native window.
struct Fake {
    home: TempDir,
    broken: Vec<Break>,
    code: Option<(&'static str, i32)>,
    calls: RefCell<Vec<(String, Value)>>,
    values: RefCell<Value>,
    outcomes: RefCell<Vec<(String, Value)>>,
}

impl Fake {
    fn new() -> Result<Self> {
        let home = tempfile::tempdir()?;
        let output = home.path().join(".dui/projects/kit/runs/one");
        fs::create_dir_all(&output)?;
        for name in ["report.json", "graph.json", "snapshot.json"] {
            fs::write(output.join(name), "{}")?;
        }
        for name in ["a.png", "b.png", "saved.png"] {
            fs::write(output.join(name), PNG)?;
        }
        fs::write(output.join("text.png"), "not a picture")?;
        let view = json!({ "enabled": false, "density": "compact" });
        Ok(Self {
            home,
            broken: Vec::new(),
            code: None,
            calls: RefCell::default(),
            values: RefCell::new(json!({ "primary": view, "secondary": view })),
            outcomes: RefCell::default(),
        })
    }

    fn broken(call: &'static str, path: &'static str, value: Value) -> Result<Self> {
        let mut fake = Self::new()?;
        fake.broken.push(Break { call, path, value });
        Ok(fake)
    }

    fn failing(call: &'static str, code: i32) -> Result<Self> {
        let mut fake = Self::new()?;
        fake.code = Some((call, code));
        Ok(fake)
    }

    fn output(&self) -> Value {
        json!(self.home.path().join(".dui/projects/kit/runs/one"))
    }

    fn named(&self, name: &str) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|(call, _)| call == name)
            .count()
    }

    fn report(&self) -> Value {
        let cell = |scenario: &str, image: &str| {
            json!({
                "scenario": scenario, "state": format!("state-{scenario}"), "width": 480,
                "status": "verified", "image": image, "elementTreeAvailable": true,
                "observation": {
                    "pixelWidth": 480, "pixelHeight": 640,
                    "assertions": [{ "passed": true }, { "passed": true }],
                },
            })
        };
        json!({
            "output": self.output(), "runtime": "gpui-kit", "os": "linux", "arch": "x86_64",
            "toolchain": { "rustc": "rustc 1.90.0", "cargo": "cargo 1.90.0" },
            "versions": { "gpui-kit": "0.10.0", "gpui-pre": "0.3.12" },
            "renderPath": "wgpu", "widths": [480], "elementTreeAvailable": true,
            "coverage": { "verified": 2, "unrenderable": 0 },
            "cells": [cell("compact-disabled", "a.png"), cell("expanded-enabled", "b.png")],
        })
    }

    fn unrendered() -> Value {
        let cell = json!({
            "status": "unrenderable", "reason": "no-render-env", "elementTreeAvailable": false,
        });
        json!({
            "elementTreeAvailable": false,
            "coverage": { "verified": 0, "unrenderable": 2 },
            "cells": [cell, cell],
        })
    }

    fn live(&self, request: &Value) -> Value {
        let launches = json!({ "hostBuilds": 1, "browserLaunches": 0, "nativeLaunches": 1 });
        let revision = self.outcomes.borrow().len();
        match request["op"].as_str() {
            Some("open") => json!({
                "session": "s1", "revision": 0, "launches": launches,
                "environment": { "os": "linux" },
            }),
            Some("inspect") => {
                let values = self.values.borrow();
                let controls: Vec<Value> = ["primary", "secondary"]
                    .iter()
                    .flat_map(|view| {
                        let values = &values[view];
                        ["enabled", "density"].map(
                            |slot| json!({ "instance": view, "slot": slot, "value": values[slot] }),
                        )
                    })
                    .collect();
                json!({ "controls": controls, "revision": revision })
            }
            Some("save") if request["expectedRevision"] == revision => {
                json!({ "status": "verified", "output": self.output(), "image": "saved.png" })
            }
            Some("set" | "reset") => {
                let id = request["requestId"].as_str().unwrap_or_default().to_owned();
                if let Some((_, known)) = self.outcomes.borrow().iter().find(|item| item.0 == id) {
                    return known.clone();
                }
                if request["expectedRevision"] != revision {
                    return json!({ "error": "stale-revision" });
                }
                let slot = request["slot"].as_str().unwrap_or_default();
                let value = match (request["op"].as_str(), request.get("value")) {
                    (Some("set"), Some(value)) => value.clone(),
                    (Some("reset"), None) => json!(false),
                    _ => return json!({ "error": "invalid-value" }),
                };
                let view = request["instance"].as_str().unwrap_or_default();
                self.values.borrow_mut()[view][slot] = value.clone();
                let expected = request.get("expect");
                let (status, reason) = match expected {
                    None => ("unverified", json!("missing-semantic-evidence")),
                    Some(rule) if slot == "enabled" && rule["checked"] == value => {
                        ("verified", Value::Null)
                    }
                    Some(_) => ("unverified", json!("semantic-mismatch")),
                };
                let outcome = json!({
                    "status": status, "reason": reason, "observedValue": value,
                    "revision": revision + 1, "elapsedMs": revision, "launches": launches,
                });
                self.outcomes.borrow_mut().push((id, outcome.clone()));
                outcome
            }
            Some("close") => json!({ "closed": true }),
            _ => json!({ "error": "invalid-request" }),
        }
    }
}

fn put(body: &mut Value, path: &str, value: &Value) {
    let (parent, name) = path.rsplit_once('/').unwrap_or_default();
    let Some(target) = body.pointer_mut(parent) else {
        panic!("No {path} to break in {body}");
    };
    match (target, name.parse::<usize>()) {
        (Value::Array(items), Ok(index)) => items[index] = value.clone(),
        (Value::Object(fields), _) if value.is_null() => {
            assert!(fields.remove(name).is_some(), "No {path} to remove");
        }
        (target, _) => target[name] = value.clone(),
    }
}

impl Dui for Fake {
    fn call(&self, args: &[&str], env: &[(&str, &str)], input: &str) -> Result<Output> {
        let over_mcp = args == ["mcp"];
        let request: Value = match args {
            ["mcp"] => {
                let mut call: Value = serde_json::from_str(input)?;
                let request = call["params"]["arguments"].take();
                let envelope = json!({
                    "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                    "params": { "name": "live", "arguments": null },
                });
                assert_eq!(call, envelope);
                assert!(input.ends_with('\n'), "the server reads whole lines");
                request
            }
            ["live", request] => serde_json::from_str(request)?,
            _ => json!({ "args": args }),
        };
        // Edits are named by their request, everything else by its operation.
        let id = request["requestId"].as_str().or(request["op"].as_str());
        let mut name = match args {
            ["run", ..] if env == [("DUI_GPUI_NO_RENDER", "1")] => "run-no-render",
            ["mcp" | "live", ..] => id.unwrap_or_default(),
            [name, ..] => name,
            [] => "",
        }
        .to_owned();
        if over_mcp {
            name.insert_str(0, "mcp-");
        }
        let repeated = self.named(&name);
        self.calls
            .borrow_mut()
            .push((name.clone(), request.clone()));
        if name == "inspect" {
            name = format!("inspect-{}", repeated + 1);
        }

        let code = if name == "run-no-render" { 5 } else { 0 };
        let mut body = match name.as_str() {
            "run" => self.report(),
            "run-no-render" => Self::unrendered(),
            "history" => json!({ "snapshots": [{ "output": self.output() }] }),
            _ => self.live(&request),
        };
        let refused = body.get("error").is_some();
        let broken = || self.broken.iter().filter(|broken| broken.call == name);
        for broken in broken().filter(|broken| broken.path.starts_with('/')) {
            if !broken.path.starts_with("/result") {
                put(&mut body, broken.path, &broken.value);
            }
        }
        if over_mcp {
            let content = json!([{ "type": "text", "text": body.to_string() }]);
            body = json!({ "id": 1, "result": { "isError": refused, "content": content } });
            for broken in broken().filter(|broken| broken.path.starts_with("/result")) {
                put(&mut body, broken.path, &broken.value);
            }
        }
        let mut stdout = format!("{body}\n");
        if let Some(broken) = broken().find(|broken| broken.path == "stdout") {
            stdout = broken.value.as_str().unwrap_or_default().into();
        }
        let wrong = self.code.filter(|(call, _)| *call == name);
        let code = match wrong {
            Some((_, wrong)) => wrong,
            None if refused && !over_mcp => 2,
            None => code,
        };
        Ok(Output {
            code,
            stdout,
            stderr: "the reason".into(),
        })
    }
}

fn failure(result: Result<Value>, case: &str) -> String {
    match result {
        Ok(summary) => panic!("{case} must fail, got {summary}"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn capture_reports_both_states_and_the_missing_environment() -> Result {
    let fake = Fake::new()?;
    let summary = capture::check(&fake, Path::new("/kit"))?;
    let state = |scenario: &str, image: &str| {
        json!({
            "scenario": scenario, "status": "verified", "image": image,
            "pixelWidth": 480, "pixelHeight": 640, "assertionsPassed": 2,
        })
    };
    let expected = json!({
        "runtime": "gpui-kit", "os": "linux", "arch": "x86_64",
        "toolchain": { "rustc": "rustc 1.90.0", "cargo": "cargo 1.90.0" },
        "versions": { "gpui-kit": "0.10.0", "gpui-pre": "0.3.12" },
        "renderPath": "wgpu", "widths": [480], "elementTreeAvailable": true,
        "states": [state("compact-disabled", "a.png"), state("expanded-enabled", "b.png")],
        "missingRenderEnv": {
            "status": 5, "unrenderable": 2, "reason": "no-render-env",
            "elementTreeAvailable": false,
        },
    });
    assert_eq!(summary, expected);
    let calls = fake.calls.borrow();
    let run = json!({ "args": ["run", "/kit", "/kit/dui.json"] });
    assert_eq!(calls[0], ("run".into(), run.clone()));
    assert_eq!(calls[1].0, "history");
    assert_eq!(calls[2], ("run-no-render".into(), run));
    Ok(())
}

#[test]
fn every_wrong_capture_answer_fails() -> Result {
    for (call, path, value, reason) in [
        (
            "run",
            "/runtime",
            json!("web"),
            r#"Expected runtime to be "gpui-kit", got "web""#,
        ),
        ("run", "/os", json!(""), "Expected text in os"),
        (
            "run",
            "/toolchain/rustc",
            json!("1.90.0"),
            "Unexpected rustc version: 1.90.0",
        ),
        (
            "run",
            "/toolchain/cargo",
            json!("rustc 1.90.0"),
            "Unexpected cargo version: rustc 1.90.0",
        ),
        (
            "run",
            "/versions/gpui-kit",
            json!("0.10.1"),
            r#"Expected gpui-kit to be "0.10.0", got "0.10.1""#,
        ),
        (
            "run",
            "/versions/gpui-pre",
            json!("0.4.0"),
            "Unexpected gpui-pre version: 0.4.0",
        ),
        (
            "run",
            "/versions/gpui-pre",
            Value::Null,
            "Expected text in gpui-pre",
        ),
        (
            "run",
            "/renderPath",
            json!("software"),
            "Unexpected render path: software",
        ),
        (
            "run",
            "/widths",
            json!([480, 800]),
            "Expected widths to be [480], got [480,800]",
        ),
        (
            "run",
            "/elementTreeAvailable",
            json!(false),
            "Expected elementTreeAvailable to be true, got false",
        ),
        (
            "run",
            "/coverage/verified",
            json!(1),
            "Expected coverage.verified to be 2, got 1",
        ),
        (
            "run",
            "/coverage/unrenderable",
            json!(1),
            "Expected coverage.unrenderable to be 0, got 1",
        ),
        ("run", "/cells", json!([]), "Expected 2 cells, got 0"),
        (
            "run",
            "/output",
            json!("/elsewhere"),
            "Archive outside the home folder: /elsewhere",
        ),
        (
            "run",
            "/output",
            json!("/none/.dui/projects/kit"),
            "Missing report.json",
        ),
        (
            "run",
            "/cells/1/status",
            json!("unverified"),
            r#"Expected status to be "verified", got "unverified""#,
        ),
        (
            "run",
            "/cells/1/image",
            Value::Null,
            "Expected text in image",
        ),
        (
            "run",
            "/cells/1/image",
            json!("missing.png"),
            "missing.png:",
        ),
        ("run", "/cells/1/image", json!("text.png"), "Not a PNG"),
        (
            "run",
            "/cells/1/image",
            json!("a.png"),
            "Two distinct GPUI states must produce distinct PNGs",
        ),
        (
            "run",
            "/cells/1/elementTreeAvailable",
            json!(false),
            "Expected elementTreeAvailable to be true, got false",
        ),
        (
            "run",
            "/cells/1/observation",
            Value::Null,
            "Expected a list in observation.assertions",
        ),
        (
            "run",
            "/cells/1/observation/assertions/1/passed",
            json!(false),
            "Failed element assertions",
        ),
        (
            "run",
            "stdout",
            json!("  \n"),
            "Empty stdout for run /kit /kit/dui.json: the reason",
        ),
        (
            "run",
            "stdout",
            json!("not JSON"),
            "run /kit /kit/dui.json: expected ident at line 1 column 2",
        ),
        (
            "history",
            "/snapshots",
            json!([]),
            "The history omits this run",
        ),
        (
            "history",
            "/snapshots/0/output",
            json!("/another/run"),
            "The history omits this run",
        ),
        (
            "run-no-render",
            "/cells",
            json!([]),
            "Expected 2 cells, got 0",
        ),
        (
            "run-no-render",
            "/coverage/verified",
            json!(1),
            "Expected coverage.verified to be 0, got 1",
        ),
        (
            "run-no-render",
            "/coverage/unrenderable",
            json!(1),
            "Expected coverage.unrenderable to be 2, got 1",
        ),
        (
            "run-no-render",
            "/elementTreeAvailable",
            json!(true),
            "Expected elementTreeAvailable to be false, got true",
        ),
        (
            "run-no-render",
            "/cells/1/status",
            json!("verified"),
            r#"Expected status to be "unrenderable", got "verified""#,
        ),
        (
            "run-no-render",
            "/cells/1/reason",
            json!("timeout"),
            r#"Expected reason to be "no-render-env", got "timeout""#,
        ),
        (
            "run-no-render",
            "/cells/1/image",
            json!("a.png"),
            "An unrendered cell names an image",
        ),
        (
            "run-no-render",
            "/cells/1/elementTreeAvailable",
            json!(true),
            "Expected elementTreeAvailable to be false, got true",
        ),
    ] {
        let case = format!("{call} {path} = {value}");
        let fake = Fake::broken(call, path, value)?;
        let error = failure(capture::check(&fake, Path::new("/kit")), &case);
        assert!(error.contains(reason), "{case}: {error}");
        assert_eq!(
            fake.calls.borrow().last().map(|last| last.0.as_str()),
            Some(call),
            "{case}"
        );
    }
    for (call, code) in [("run", 1), ("history", 1), ("run-no-render", 0)] {
        let fake = Fake::failing(call, code)?;
        let error = failure(capture::check(&fake, Path::new("/kit")), call);
        assert!(error.contains(&code.to_string()), "{call}: {error}");
        assert_eq!(
            fake.calls.borrow().last().map(|last| last.0.as_str()),
            Some(call)
        );
    }
    for name in ["report.json", "graph.json", "snapshot.json"] {
        let fake = Fake::new()?;
        fs::remove_file(
            fake.home
                .path()
                .join(".dui/projects/kit/runs/one")
                .join(name),
        )?;
        let error = failure(capture::check(&fake, Path::new("/kit")), name);
        assert_eq!(error, format!("Missing {name}"));
    }
    Ok(())
}

#[test]
fn a_silent_command_reports_its_error_output() -> Result {
    let fake = Fake::broken("run", "stdout", json!(""))?;
    let error = failure(capture::check(&fake, Path::new("/kit")), "silence");
    assert_eq!(error, "Empty stdout for run /kit /kit/dui.json: the reason");
    Ok(())
}

#[test]
fn live_edits_keep_views_apart_and_close_the_session() -> Result {
    let fake = Fake::new()?;
    let mut summary = live::check(&fake, Path::new("/kit"))?;
    let cold = summary["coldOpenMs"].take();
    assert!(cold.as_f64().is_some_and(|ms| ms >= 0.0), "{cold}");
    let expected = json!({
        "fixture": "fixtures/gpui-kit", "environment": { "os": "linux" }, "coldOpenMs": null,
        // Edits 5 to 34 took as many milliseconds as their revision before the edit.
        "samples": 30, "p50Ms": 19.0, "p95Ms": 33.0,
        "coldLaunches": { "hostBuilds": 1, "browserLaunches": 0, "nativeLaunches": 1 },
        "warmDelta": { "hostBuilds": 0, "nativeLaunches": 0 },
        "secondInstanceRetainedState": true,
        "missingSemanticEvidenceReason": "missing-semantic-evidence",
        "mismatchSemanticEvidenceReason": "semantic-mismatch",
        "savedStatus": "verified",
    });
    assert_eq!(summary, expected);

    let calls = fake.calls.borrow();
    let cell = json!({ "state": "state-compact-disabled", "width": 480 });
    let open = json!({
        "op": "open", "project": "/kit", "manifest": "/kit/dui.json", "run": fake.output(),
        "cell": cell, "requestId": "gpui-open-1",
    });
    let request = |op: &str, more: Value| {
        let mut request = json!({ "op": op, "session": "s1", "cell": cell });
        for (name, value) in more.as_object().into_iter().flatten() {
            request[name] = value.clone();
        }
        request
    };
    let inspect = request("inspect", json!({}));
    // Views, slots, values, revisions and evidence of the edits before the benchmark.
    let first = request(
        "set",
        json!({
            "instance": "primary", "slot": "enabled", "value": true, "expectedRevision": 0,
            "requestId": "edit-primary-enabled-1",
            "expect": { "label": "Primary alerts", "checked": true },
        }),
    );
    let second = request(
        "set",
        json!({
            "instance": "secondary", "slot": "enabled", "value": true, "expectedRevision": 1,
            "requestId": "edit-secondary-enabled-1",
            "expect": { "label": "Secondary alerts", "checked": true },
        }),
    );
    let reset = request(
        "reset",
        json!({
            "instance": "primary", "slot": "enabled", "expectedRevision": 2,
            "requestId": "reset-primary-enabled-1",
            "expect": { "label": "Primary alerts", "checked": false },
        }),
    );
    let missing = request(
        "set",
        json!({
            "instance": "primary", "slot": "density", "value": "expanded", "expectedRevision": 3,
            "requestId": "edit-missing-evidence",
        }),
    );
    let mismatch = request(
        "set",
        json!({
            "instance": "primary", "slot": "density", "value": "compact", "expectedRevision": 4,
            "requestId": "edit-mismatch-evidence",
            "expect": { "label": "Primary density: expanded" },
        }),
    );
    let mut expected = vec![
        (
            "run".to_owned(),
            json!({ "args": ["run", "/kit", "/kit/dui.json"] }),
        ),
        ("gpui-open-1".into(), open),
        ("inspect".into(), inspect.clone()),
        ("mcp-inspect".into(), inspect.clone()),
        ("mcp-edit-primary-enabled-1".into(), first.clone()),
        ("edit-primary-enabled-1".into(), first),
        ("inspect".into(), inspect.clone()),
        ("edit-secondary-enabled-1".into(), second),
        ("reset-primary-enabled-1".into(), reset),
        ("inspect".into(), inspect),
        ("edit-missing-evidence".into(), missing),
        ("edit-mismatch-evidence".into(), mismatch),
    ];
    expected.extend((0..30).map(|index| {
        let (id, value) = (format!("bench-{index}"), index % 2 == 0);
        let edit = json!({
            "instance": "primary", "slot": "enabled", "value": value,
            "expectedRevision": index + 5, "requestId": id,
            "expect": { "label": "Primary alerts", "checked": value },
        });
        (id, request("set", edit))
    }));
    let save = json!({ "expectedRevision": 35, "requestId": "gpui-save-1" });
    expected.push(("gpui-save-1".into(), request("save", save)));
    expected.push(("close".into(), json!({ "op": "close", "session": "s1" })));
    assert_eq!(*calls, expected);
    Ok(())
}

#[test]
fn every_wrong_live_answer_fails_after_closing_the_session() -> Result {
    let launches =
        |builds: u8, native: u8| json!({ "hostBuilds": builds, "nativeLaunches": native });
    for (call, path, value, reason) in [
        (
            "gpui-open-1",
            "/revision",
            json!(1),
            "Expected revision to be 0, got 1",
        ),
        (
            "gpui-open-1",
            "/launches/browserLaunches",
            json!(1),
            "Expected launches.browserLaunches to be 0, got 1",
        ),
        (
            "gpui-open-1",
            "/launches/nativeLaunches",
            json!(0),
            "Expected launches.nativeLaunches to be 1, got 0",
        ),
        (
            "inspect-1",
            "/controls/1/value",
            json!("expanded"),
            "The CLI and MCP report different controls",
        ),
        (
            "mcp-inspect",
            "/controls/1/value",
            json!("expanded"),
            "The CLI and MCP report different controls",
        ),
        (
            "mcp-inspect",
            "/result/isError",
            json!(true),
            "Expected result.isError to be false, got true",
        ),
        (
            "mcp-edit-primary-enabled-1",
            "/result/isError",
            json!(true),
            "Expected result.isError to be false, got true",
        ),
        (
            "mcp-edit-primary-enabled-1",
            "/result/content",
            json!([]),
            "Expected text in result.content.0.text",
        ),
        (
            "mcp-edit-primary-enabled-1",
            "stdout",
            json!(""),
            "EOF while parsing a value at line 1 column 0",
        ),
        (
            "mcp-edit-primary-enabled-1",
            "/status",
            json!("unverified"),
            r#"Expected status to be "verified", got "unverified""#,
        ),
        (
            "mcp-edit-primary-enabled-1",
            "/observedValue",
            json!(false),
            "Expected observedValue to be true, got false",
        ),
        (
            "mcp-edit-primary-enabled-1",
            "/revision",
            json!(2),
            "Expected revision to be 1, got 2",
        ),
        (
            "edit-primary-enabled-1",
            "/revision",
            json!(2),
            "Expected revision to be 1, got 2",
        ),
        (
            "inspect-2",
            "/controls/0/value",
            json!(false),
            "View primary must keep its own state. Expected value to be true, got false",
        ),
        (
            "inspect-2",
            "/controls/2/value",
            json!(true),
            "View secondary must keep its own state. Expected value to be false, got true",
        ),
        (
            "edit-secondary-enabled-1",
            "/status",
            json!("unverified"),
            r#"Expected status to be "verified", got "unverified""#,
        ),
        (
            "edit-secondary-enabled-1",
            "/observedValue",
            json!(false),
            "Expected observedValue to be true, got false",
        ),
        (
            "reset-primary-enabled-1",
            "/status",
            json!("unverified"),
            r#"Expected status to be "verified", got "unverified""#,
        ),
        (
            "reset-primary-enabled-1",
            "/observedValue",
            json!(true),
            "Expected observedValue to be false, got true",
        ),
        (
            "inspect-3",
            "/controls/0/value",
            json!(true),
            "View primary must keep its own state. Expected value to be false, got true",
        ),
        (
            "inspect-3",
            "/controls/2/value",
            json!(false),
            "View secondary must keep its own state. Expected value to be true, got false",
        ),
        (
            "inspect-3",
            "/controls/2/slot",
            json!("other"),
            "No enabled control for secondary",
        ),
        (
            "edit-missing-evidence",
            "/status",
            json!("verified"),
            r#"Expected status to be "unverified", got "verified""#,
        ),
        (
            "edit-missing-evidence",
            "/reason",
            json!("semantic-mismatch"),
            r#"Expected reason to be "missing-semantic-evidence", got "semantic-mismatch""#,
        ),
        (
            "edit-missing-evidence",
            "/observedValue",
            json!("compact"),
            r#"Expected observedValue to be "expanded", got "compact""#,
        ),
        (
            "edit-mismatch-evidence",
            "/status",
            json!("verified"),
            r#"Expected status to be "unverified", got "verified""#,
        ),
        (
            "edit-mismatch-evidence",
            "/reason",
            json!("missing-semantic-evidence"),
            r#"Expected reason to be "semantic-mismatch", got "missing-semantic-evidence""#,
        ),
        (
            "edit-mismatch-evidence",
            "/observedValue",
            json!("expanded"),
            r#"Expected observedValue to be "compact", got "expanded""#,
        ),
        (
            "bench-7",
            "/status",
            json!("unverified"),
            r#"Expected status to be "verified", got "unverified""#,
        ),
        (
            "bench-7",
            "/observedValue",
            json!(true),
            "Expected observedValue to be false, got true",
        ),
        ("bench-7", "/elapsedMs", Value::Null, "No edit time"),
        ("bench-7", "/revision", json!(1), r#"Live "set" failed (2)"#),
        (
            "bench-29",
            "/launches",
            launches(2, 1),
            "Expected no hostBuilds during warm edits, got 1",
        ),
        (
            "bench-29",
            "/launches",
            launches(1, 2),
            "Expected no nativeLaunches during warm edits, got 1",
        ),
        (
            "gpui-save-1",
            "/status",
            json!("unverified"),
            r#"Expected status to be "verified", got "unverified""#,
        ),
        (
            "gpui-save-1",
            "/image",
            json!("missing.png"),
            "missing.png:",
        ),
        ("gpui-save-1", "/image", json!("text.png"), "Not a PNG"),
    ] {
        let case = format!("{call} {path} = {value}");
        let fake = Fake::broken(call, path, value)?;
        let error = failure(live::check(&fake, Path::new("/kit")), &case);
        assert!(error.contains(reason), "{case}: {error}");
        assert_eq!(
            fake.named("close"),
            1,
            "{case} must still close the session"
        );
    }
    for call in [
        "inspect-1",
        "mcp-inspect",
        "mcp-edit-primary-enabled-1",
        "edit-primary-enabled-1",
        "edit-secondary-enabled-1",
        "reset-primary-enabled-1",
        "edit-missing-evidence",
        "edit-mismatch-evidence",
        "bench-0",
        "gpui-save-1",
    ] {
        let fake = Fake::failing(call, 1)?;
        let error = failure(live::check(&fake, Path::new("/kit")), call);
        let reason = if call.starts_with("mcp") {
            "MCP exited 1: the reason"
        } else {
            "failed (1)"
        };
        assert!(error.contains(reason), "{call}: {error}");
        assert_eq!(
            fake.named("close"),
            1,
            "{call} must still close the session"
        );
    }
    // The CLI and MCP agree on these wrong answers.
    let one = json!([{ "instance": "primary", "slot": "enabled", "value": false }]);
    for (path, value, reason) in [
        ("/controls", one, "Expected 4 controls, got 1"),
        (
            "/controls/0/value",
            json!(true),
            "View primary must keep its own state.",
        ),
        (
            "/controls/2/value",
            json!(true),
            "View secondary must keep its own state.",
        ),
    ] {
        let mut fake = Fake::broken("inspect-1", path, value.clone())?;
        fake.broken.push(Break {
            call: "mcp-inspect",
            path,
            value,
        });
        let error = failure(live::check(&fake, Path::new("/kit")), path);
        assert!(error.starts_with(reason), "{path}: {error}");
        assert_eq!(fake.named("close"), 1);
    }
    Ok(())
}

#[test]
fn nothing_opens_without_the_captured_state() -> Result {
    for (call, path, value) in [
        ("run", "/cells/0/scenario", json!("other")),
        ("gpui-open-1", "/session", Value::Null),
    ] {
        let fake = Fake::broken(call, path, value)?;
        failure(live::check(&fake, Path::new("/kit")), path);
        assert_eq!(fake.named("close"), 0);
    }
    for call in ["run", "gpui-open-1"] {
        failure(
            live::check(&Fake::failing(call, 1)?, Path::new("/kit")),
            call,
        );
    }
    Ok(())
}

#[test]
fn a_silent_close_fails_and_never_hides_an_earlier_failure() -> Result {
    let fake = Fake::broken("close", "stdout", json!(""))?;
    let error = failure(live::check(&fake, Path::new("/kit")), "close");
    assert!(error.starts_with("Empty stdout for live"), "{error}");
    let mut fake = Fake::broken("close", "stdout", json!(""))?;
    fake.code = Some(("bench-0", 1));
    let error = failure(live::check(&fake, Path::new("/kit")), "bench");
    assert!(error.starts_with("Live \"set\" failed (1)"), "{error}");
    Ok(())
}

#[test]
fn percentiles_take_the_nearest_rank() {
    let samples: Vec<f64> = (1..=30).map(f64::from).collect();
    assert_eq!(live::percentile(&samples, 0.5), 15.0);
    assert_eq!(live::percentile(&samples, 0.95), 29.0);
    assert_eq!(live::percentile(&[1.23456], 0.0), 1.235);
    assert_eq!(live::percentile(&[1.0, 2.0], 1.0), 2.0);
}

#[test]
fn a_picture_needs_the_png_signature() -> Result {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("a.png");
    assert!(png(&path).is_err());
    fs::write(&path, &PNG[..7])?;
    assert!(png(&path).is_err());
    fs::write(&path, PNG)?;
    png(&path)
}

#[test]
fn arguments_name_one_check() {
    for args in [&[][..], &["other"], &["capture", "dui", "more"]] {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        assert_eq!(failure(crate::run(&args), "arguments"), crate::USAGE);
    }
}

#[cfg(unix)]
#[test]
fn a_command_runs_in_its_own_home_with_the_callers_toolchain() -> Result {
    let sh = |known: bool, script: &str| {
        let cli = crate::Cli::new("/bin/sh".into(), "/isolated".into(), |_| known);
        cli.call(&["-c", script], &[("EXTRA", "1")], "input\n")
    };
    let output = sh(true, "cat; echo $HOME $EXTRA; echo why >&2; exit 5")?;
    assert_eq!(output.stdout, "input\n/isolated 1\n");
    assert_eq!((output.code, output.stderr.as_str()), (5, "why\n"));
    assert_eq!(sh(true, "kill -9 $$")?.code, 1);
    assert_eq!(sh(true, r"printf '\377'")?.stdout, "\u{fffd}");

    let tools = "echo $RUSTUP_HOME; echo $CARGO_HOME";
    let user = std::env::home_dir().ok_or("no home folder")?;
    let defaults = format!("{0}/.rustup\n{0}/.cargo\n", user.display());
    assert_eq!(sh(false, tools)?.stdout, defaults);
    let own = |name| std::env::var(name).unwrap_or_default();
    let kept = format!("{}\n{}\n", own("RUSTUP_HOME"), own("CARGO_HOME"));
    assert_eq!(sh(true, tools)?.stdout, kept);
    Ok(())
}
