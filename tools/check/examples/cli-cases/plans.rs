//! Plan the same cells for equivalent imports, over CLI and MCP, and keep cells that a stopped
//! run did not attempt in every count.
use super::{Case, Path, Result, Value, array, env, fs, hosts::Mcp, json, path, read, string};

const HOOKS: &str = r#"import { choose as useChoice } from "./hooks";"#;

/// Facts without positions, in one order.
fn facts(scan: &Value) -> Vec<String> {
    let mut facts: Vec<_> = array(&scan["facts"])
        .iter()
        .map(|fact| {
            let mut kept = pick(
                fact,
                &[
                    "file",
                    "owner",
                    "kind",
                    "label",
                    "shape",
                    "textWhenTrue",
                    "textWhenFalse",
                ],
            );
            if fact["predicate"].is_object() {
                kept["predicate"] = pick(&fact["predicate"], &["operator", "value"]);
            }
            kept.to_string()
        })
        .collect();
    facts.sort();
    facts
}
fn pick(value: &Value, keys: &[&str]) -> Value {
    let fields = keys
        .iter()
        .map(|key| ((*key).to_owned(), value[key].clone()));
    Value::Object(fields.collect())
}
/// The plan and verdict of a run without its times and paths.
fn verdict(report: &Value) -> Value {
    let mut kept = pick(
        report,
        &[
            "remainingPlans",
            "coverage",
            "unobservedBranches",
            "runtimeOnlyInstrumentedBranches",
        ],
    );
    let list = |key: &str, keys: &[&str]| -> Vec<Value> {
        let items = array(&report[key]).iter();
        items.map(|item| pick(item, keys)).collect()
    };
    kept["scenarios"] = json!(list(
        "scenarios",
        &[
            "scenario",
            "plannedStates",
            "remainingStates",
            "termination"
        ],
    ));
    kept["cells"] = json!(list(
        "cells",
        &[
            "scenario",
            "path",
            "state",
            "width",
            "planIndex",
            "status",
            "reason",
            "input"
        ],
    ));
    kept
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let source = fs::read_to_string(env::current_dir()?.join("fixtures/toggle/main.tsx"))?;
    ensure!(source.contains(HOOKS), "the fixture changed its import");
    let compiler = imports(c, &source)?;
    let project = c.dir.path().join("reexport");
    let mut mcp = Mcp::open(c)?;
    let args = json!({"project":project,"manifest":project.join("dui.json")});
    let (failed, served) = mcp.call("scan", args)?;
    assert!(!failed);
    let scan = c.run(&["scan", path(&project), path(&project.join("dui.json"))])?;
    assert_eq!(scan, served, "CLI and MCP scans differ");
    let full = full_plan(c, &mut mcp, &project)?;
    let stopped = stopped_plan(c, &mut mcp, &project)?;
    Ok(json!({
        "fixture": "fixtures/toggle",
        "compiler": compiler,
        "aliasReexportMatch": true,
        "fullPlan": full,
        "convergenceGuard": stopped,
    }))
}

/// A hook imported directly, by another name and through another file gives the same facts.
fn imports(c: &Case, source: &str) -> Result<Value> {
    let direct = source
        .replacen(HOOKS, r#"import { useState } from "react";"#, 1)
        .replace("useChoice", "useState");
    let alias = source.replacen(
        HOOKS,
        r#"import { useState as useChoice } from "react";"#,
        1,
    );
    let mut scans = Vec::new();
    for (name, text) in [
        ("direct", direct.as_str()),
        ("alias", &alias),
        ("reexport", source),
    ] {
        let project = c.app("toggle", name)?;
        fs::write(project.join("main.tsx"), text)?;
        let scan = c.run(&["scan", path(&project), path(&project.join("dui.json"))])?;
        assert_eq!(scan["diagnostics"], json!([]), "{name}");
        let compiler = string(&scan["compiler"]);
        assert!(
            compiler.starts_with("7.") || compiler.starts_with("6."),
            "expected TypeScript 6 or 7, got {compiler}"
        );
        scans.push(scan);
    }
    let direct = facts(&scans[0]);
    assert_eq!(direct, facts(&scans[1]), "an alias changed the facts");
    assert_eq!(direct, facts(&scans[2]), "a re-export changed the facts");
    for kind in ["slot", "branch"] {
        let found = array(&scans[0]["facts"]).iter();
        assert_eq!(found.filter(|fact| fact["kind"] == kind).count(), 2);
    }
    Ok(scans[0]["compiler"].take())
}

/// Run one manifest over CLI and MCP. Both must agree, also on failure.
fn both(
    c: &Case,
    mcp: &mut Mcp,
    project: &Path,
    manifest: &Path,
    name: &str,
    code: i32,
) -> Result<Value> {
    let [cli_out, mcp_out] = ["cli", "mcp"].map(|kind| c.dir.path().join(format!("{kind}-{name}")));
    let args = ["run", path(project), path(manifest), path(&cli_out)];
    let cli = c.invoke("home", &args, code)?;
    let (failed, served) = mcp.call(
        "run",
        json!({"project":project,"manifest":manifest,"output":mcp_out}),
    )?;
    assert_eq!(failed, code != 0, "{name}");
    assert_eq!(
        verdict(&cli),
        verdict(&served),
        "{name}: CLI and MCP differ"
    );
    Ok(cli)
}

fn full_plan(c: &Case, mcp: &mut Mcp, project: &Path) -> Result<Value> {
    let report = both(c, mcp, project, &project.join("dui.json"), "full", 0)?;
    let coverage = &report["coverage"];
    for (key, count) in [
        ("planned", 18),
        ("captured", 18),
        ("capturedRenderable", 18),
        ("attempted", 18),
        ("verified", 18),
        ("renderable", 18),
        ("unrenderable", 0),
        ("branchOutcomes", 4),
        ("observedBranchOutcomes", 4),
    ] {
        assert_eq!(coverage[key], count, "{key}");
    }
    for key in ["unobservedBranches", "runtimeOnlyInstrumentedBranches"] {
        assert_eq!(report[key], json!([]), "{key}");
    }
    let termination = &report["scenarios"][0]["termination"];
    assert_eq!(*termination, "exhausted");
    Ok(json!({
        "cellsVerified": coverage["verified"],
        "cellsRenderable": coverage["renderable"],
        "branchesObserved": coverage["observedBranchOutcomes"],
        "branchesTarget": coverage["branchOutcomes"],
        "termination": termination,
        "cliMcpIdentical": true,
    }))
}

/// A run that stops after a round without progress still lists every planned cell.
fn stopped_plan(c: &Case, mcp: &mut Mcp, project: &Path) -> Result<Value> {
    let mut spec = read(project.join("dui.json"))?;
    spec["maxNoImprovementRounds"] = json!(1);
    let manifest = project.join("dui-stagnant.json");
    fs::write(&manifest, spec.to_string())?;
    let report = both(c, mcp, project, &manifest, "stagnant", 5)?;
    let scenario = &report["scenarios"][0];
    assert_eq!(scenario["termination"], "no-improvement");
    let coverage = &report["coverage"];
    assert_eq!(coverage["observedBranchOutcomes"], 4);
    assert!(report["remainingPlans"].as_u64() > Some(0), "{report}");
    let count = |key: &str| {
        let count = coverage[key].as_u64();
        count.ok_or_else(|| format!("missing {key}: {coverage}"))
    };
    let [renderable, attempted] = [count("renderable")?, count("attempted")?];
    assert_eq!(count("planned")?, renderable);
    assert_eq!(count("captured")?, attempted);
    assert_eq!(count("capturedRenderable")?, attempted);
    assert!(renderable > attempted, "{coverage}");
    let cells = array(&report["cells"]);
    assert_eq!(cells.len() as u64, renderable);
    let left = cells.iter().filter(|cell| cell["reason"] == "not-rendered");
    assert_eq!(left.count() as u64, renderable - attempted);
    let graph = read(c.dir.path().join("cli-stagnant/graph.json"))?;
    let nodes = array(&graph["nodes"]).iter();
    assert_eq!(
        nodes.filter(|node| node["kind"] == "cell").count(),
        cells.len(),
        "graph.json lost planned cells"
    );
    Ok(json!({
        "plannedStates": scenario["plannedStates"],
        "attemptedCells": attempted,
        "renderableCells": renderable,
        "remainingPlans": report["remainingPlans"],
        "branchesObserved": coverage["observedBranchOutcomes"],
        "termination": scenario["termination"],
        "cliMcpIdentical": true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_ignore_positions_but_keep_meaning() {
        let scan = |start: u8, kind: &str| {
            json!({"facts":[
                {"file":"b.tsx","owner":"B","kind":kind,"start":start},
                {"file":"a.tsx","owner":"A","kind":"branch","start":start,
                 "predicate":{"operator":"truthy","start":start}},
            ]})
        };
        assert_eq!(facts(&scan(1, "slot")), facts(&scan(9, "slot")));
        assert_ne!(facts(&scan(1, "slot")), facts(&scan(1, "form")));
    }
}
