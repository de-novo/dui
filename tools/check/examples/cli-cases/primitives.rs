//! Plan the states of a UI SDK primitive from its compiler types and check that the captured
//! parts are present or absent as declared.
use super::{Case, Command, Result, Stdio, Value, array, find, fs, json, path, read, string};
use std::io::Write;

const PRIMITIVE: &str = "lookup-control";
const WIDTHS: [u32; 2] = [390, 1440];

/// Ajv is a Node API. This process passes it one value and reads the verdict.
fn rule_pack() -> Result {
    let pack = read("rules/ui-sdk.json")?;
    let mut child = Command::new("node")
        .args(["scripts/validate-schema.mts", "rules/schema.json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    writeln!(
        child.stdin.take().ok_or("missing Ajv input")?,
        "{}",
        json!({"value":pack})
    )?;
    let out = child.wait_with_output()?;
    let verdict = String::from_utf8(out.stdout)?;
    ensure!(
        out.status.success() && verdict.trim() == "null",
        "rules/ui-sdk.json: {verdict}"
    );
    Ok(())
}

/// The key that a cell's input uses for a fact.
fn key(fact: &Value) -> String {
    format!(
        "{}#{}:{}:{}",
        string(&fact["file"]),
        fact["start"],
        fact["end"],
        string(&fact["kind"])
    )
}

pub(super) fn check(c: &Case) -> Result<Value> {
    rule_pack()?;
    let app = c.app("ui-sdk-primitives", "app")?;
    fs::write(
        app.join("unresolved.tsx"),
        include_str!("primitives/unresolved.tsx"),
    )?;
    let out = c.dir.path().join("out");
    fs::create_dir_all(&out)?;
    let report = c.run(&["run", path(&app), path(&app.join("dui.json")), path(&out)])?;
    let facts = read(out.join("facts.json"))?;
    let compiler = read(app.join("node_modules/typescript/package.json"))?;
    assert_eq!(facts["compiler"], compiler["version"]);
    let [value, open] = declared(&facts["facts"])?;
    assert_eq!(report["unobservedSlots"], json!([]));
    for width in WIDTHS {
        captured(&report, width, &value, &open)?;
    }
    let limits = report["primitiveLimitations"].as_array();
    let limits = limits.ok_or("missing primitive limitations")?;
    let text = "not a state key, its negation, or a strict literal equality";
    assert!(
        limits
            .iter()
            .any(|entry| entry["primitive"] == "unresolved-probe"
                && array(&entry["limitations"]).iter().any(|limit| {
                    limit["reason"]
                        .as_str()
                        .is_some_and(|reason| reason.contains(text))
                })),
        "{limits:?}"
    );
    Ok(json!({
        "ok": true,
        "cells": array(&report["cells"]).len(),
        "widths": WIDTHS,
        "primitive": PRIMITIVE,
        "limitations": limits.len(),
    }))
}

/// The declared state and parts. Returns the input keys of the value and open states.
fn declared(facts: &Value) -> Result<[String; 2]> {
    let primitive = array(facts)
        .iter()
        .find(|fact| fact["kind"] == "primitive" && fact["primitive"] == PRIMITIVE)
        .ok_or_else(|| format!("missing {PRIMITIVE}: {facts}"))?;
    let state = &primitive["state"];
    assert_eq!(state["controls"], json!({"open":"open","value":"value"}));
    for (name, kind) in [("value", "string"), ("open", "union")] {
        let field = find(&state["shape"]["fields"], "name", name);
        assert_eq!(field["shape"]["kind"], kind, "{name}");
    }
    for (name, predicate) in [
        ("clear", json!({"operator":"neq","key":"value","value":""})),
        ("popup", json!({"operator":"truthy","key":"open"})),
    ] {
        assert_eq!(
            find(&primitive["slots"], "name", name)["present"],
            json!({"status":"resolved","predicate":predicate}),
            "{name}"
        );
    }
    let slots: Vec<_> = array(facts)
        .iter()
        .filter(|fact| fact["kind"] == "slot" && fact["primitive"].is_object())
        .collect();
    assert_eq!(slots.len(), 2, "{slots:?}");
    let slot = |state: &str| {
        slots
            .iter()
            .find(|slot| slot["primitive"]["state"] == state)
            .map(|slot| key(slot))
            .ok_or_else(|| format!("no React state controls {state}: {slots:?}"))
    };
    Ok([slot("value")?, slot("open")?])
}

fn captured(report: &Value, width: u32, value: &str, open: &str) -> Result {
    let cells: Vec<_> = array(&report["cells"])
        .iter()
        .filter(|cell| cell["width"] == width)
        .collect();
    assert!(cells.len() >= 8, "{} cells at {width}", cells.len());
    let cell = |text: &str, shown: bool| {
        cells
            .iter()
            .find(|cell| cell["input"][value] == text && cell["input"][open] == shown)
            .ok_or_else(|| format!("missing value {text:?}, open {shown} at {width}"))
    };
    for text in ["", "sample"] {
        for shown in [false, true] {
            cell(text, shown)?;
        }
    }
    for cell in &cells {
        assert_eq!(cell["status"], "verified", "{cell}");
        assert!(cell["image"].is_string(), "{cell}");
        let checks = array(&cell["observation"]["assertions"]);
        assert!(checks.iter().all(|check| *check == true), "{cell}");
    }
    for (cell, present) in [(cell("", false)?, false), (cell("sample", true)?, true)] {
        for part in ["clear", "popup"] {
            let selector = format!("[data-slot=\"{PRIMITIVE}-{part}\"]");
            assert!(
                array(&cell["checks"])
                    .iter()
                    .any(|check| { check["selector"] == selector && check["present"] == present }),
                "{part} at {width}: {}",
                cell["checks"]
            );
        }
    }
    Ok(())
}
