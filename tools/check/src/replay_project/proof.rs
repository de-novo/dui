//! Bind reports to the retained raw observations and controlled inputs.
use super::{Manifest, Path, Result, Value, capture, digest, json};

fn hashes(dir: &Path, files: &[&str]) -> Result<Value> {
    let mut names = serde_json::Map::new();
    for path in files {
        names.insert(path.to_string(), json!(digest(dir.join(path))?));
    }
    Ok(Value::Object(names))
}

pub(super) fn fixtures() -> Result<Value> {
    hashes(
        Path::new("fixtures/state-replay"),
        &[
            "index.html",
            "client.ts",
            "catalog.built.css",
            "inputs.json",
        ],
    )
}

pub(super) fn evidence(dir: &Path) -> Result<Value> {
    hashes(
        dir,
        &[
            "graph.json",
            "graph-run.json",
            "plan.json",
            "restored.json",
            "run.json",
            "model.json",
            "clean.json",
            "clean-run.json",
            "replay-tree.json",
            "clean-tree.json",
            "replay-boxes.json",
            "clean-boxes.json",
            "invalid-edge.json",
            "stale.json",
            "edited.json",
            "web-replay.png",
            "web-clean.png",
            "desktop-replay.png",
            "desktop-clean.png",
            "web-replay.json",
            "web-clean.json",
            "desktop-replay.json",
            "desktop-clean.json",
        ],
    )
}

fn hash(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn build(files: &Value) -> bool {
    hash(&files["index.html"]) && files.as_object().is_some_and(|m| m.values().all(hash))
}

pub(super) fn inputs(spec: &Manifest, dir: &Path, input: &Value) -> Result<Value> {
    let web = &input["viewers"]["web"];
    if input["specSha256"] != digest(super::SPEC)?
        || input["fixtures"] != fixtures()?
        || input["revision"] != spec.dashboard.revision
        || input["packageManager"] != spec.dashboard.package_manager
        || input["catalog"] != capture::artifact_set(&dir.join("catalog"))?
        || !hash(&input["catalog"]["client.js"])
        || !build(&input["dashboard"])
        || !build(web)
        || !web
            .as_object()
            .is_some_and(|m| m.keys().any(|k| k.ends_with(".wasm")))
        || !hash(&input["viewers"]["desktop"])
        || !hash(&input["binarySha256"])
    {
        return Err("project inputs have changed or are incomplete".into());
    }
    hashes(
        dir,
        &["inputs.json", "reference-390.json", "reference-1440.json"],
    )
}

pub(super) fn metrics(run: &Value, search: &Value, case: &super::Case, graph: &Value) -> Result {
    if ["mapMs", "searchMs", "restoreMs", "coldMs"]
        .iter()
        .any(|k| run[k].as_u64().is_none())
        || ["maxWorkerRssBytes", "traceBytes"]
            .iter()
            .any(|k| search[k].as_u64().is_none_or(|n| n == 0))
        || ["workerMs", "elapsedMs"]
            .iter()
            .any(|k| search[k].as_f64().is_none_or(|n| n < 0.0))
        || search["plannedSteps"] != case.actions.len()
        || search["unvisited"] != super::list(&graph["unvisited"], "unvisited")?.len()
    {
        return Err("incomplete or inconsistent exploration measurements".into());
    }
    Ok(())
}
