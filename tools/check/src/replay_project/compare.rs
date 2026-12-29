//! Re-evaluate the raw CLI, model, layout and browser artifacts. A saved
//! verdict is never a substitute for the files it summarizes.
use super::{Case, Manifest, Path, Result, Value, digest, fs, json, list, read, screen};

mod restore;
#[cfg(test)]
mod tests;

fn known_id(id: &str, label: &str, tabs: bool) -> bool {
    if tabs {
        id.ends_with(&format!("-trigger-{label}"))
    } else {
        id == label
    }
}

fn transition_counts(case: &Case, graph: &Value) -> Result<Value> {
    let paths = list(&graph["replays"], "replays")?;
    let [path] = paths else {
        return Err("expected a single observed path".into());
    };
    let steps = list(&path["trace"]["replay"]["steps"], "steps")?;
    let edges = list(&graph["transitions"], "transitions")?;
    let gaps = list(&graph["gaps"], "gaps")?;
    if path["id"] != "r0" || path["verification"] != "matched" || steps.len() != case.actions.len()
    {
        return Err("unverified or incomplete path".into());
    }
    let mut matched = 0;
    let mut missed = vec![];
    let mut blocked = 0;
    for (i, (action, result)) in case.actions.iter().zip(&case.outcomes).enumerate() {
        let (kind, label) = action.split_once(' ').ok_or("expected target")?;
        let step = &steps[i];
        let target = step["targetId"].as_str().ok_or("missing actual target")?;
        let dispatched = i < case.transitions();
        let command = format!("{kind} {target}");
        if step["kind"] != kind
            || !known_id(target, label, case.tabs())
            || step["outcome"] != *result
        {
            missed.push(action);
            continue;
        }
        if dispatched {
            let Some(edge) = edges.get(i) else {
                missed.push(action);
                continue;
            };
            if edge["from"] != json!({"replay":"r0","visit":i})
                || edge["to"] != json!({"replay":"r0","visit":i+1})
                || edge["step"] != format!("replay/steps/{i}")
                || edge["action"] != command
                || !step["effects"].is_object()
                || !step["effects"]["markup"].is_boolean()
                || edge["markupChanged"] != step["effects"]["markup"]
                || edge["sampleRef"] != step["sampleId"]
                || (kind == "input" && step["sampleId"] != "term")
            {
                missed.push(action);
                continue;
            }
            matched += 1;
        } else if gaps.iter().any(|g| {
            g["action"] == command
                && g["reason"] == *result
                && g["at"] == json!({"replay":"r0","visit":i})
        }) && step.get("effects").is_none()
        {
            blocked += 1;
        } else {
            missed.push(action);
        }
    }
    let observations = case.text.len() - 1;
    Ok(json!({
        "referenceTransitions":observations,"expectedEdges":case.transitions(),
        "matchedEdges":matched, "missed":missed, "blocked":blocked,
        "falsePositives":edges.len().saturating_sub(matched),
        "unvisited":list(&graph["unvisited"],"unvisited")?.len(),
        "failures":list(&graph["failed"],"failures")?.len(),
        "unresolved":list(&graph["unresolved"],"unresolved")?.len(),
        "sourceCandidates":list(&graph["candidates"],"candidates")?.len(),
        "totalPossibleActions":Value::Null,
    }))
}

fn control<'a>(page: &'a Value, name: &str, tabs: bool) -> Result<&'a Value> {
    let mut matches = list(&page["controls"], "controls")?.iter().filter(|item| {
        item["targetId"]
            .as_str()
            .is_some_and(|id| known_id(id, name, tabs))
    });
    let one = matches
        .next()
        .ok_or_else(|| format!("missing observed {name}"))?;
    if matches.next().is_some() {
        return Err("ambiguous observed control".into());
    }
    Ok(one)
}

fn compare_visits(case: &Case, graph: &Value, observed: &[Value]) -> Result<Vec<String>> {
    let pages = list(&graph["replays"][0]["trace"]["pages"], "visits")?;
    if pages.len() != case.transitions() + 1 || observed.len() != case.text.len() {
        return Err("unexpected visit count".into());
    }
    let mut differences = vec![];
    for (visit, (reference, page)) in observed.iter().zip(pages).enumerate() {
        let text = if case.tabs() {
            let mut chosen = case
                .labels()
                .into_iter()
                .filter(|label| reference[label]["selected"] == true);
            let label = chosen.next().ok_or("no native tab is selected")?;
            if chosen.next().is_some() {
                return Err("ambiguous native selection".into());
            }
            &reference[label]["name"]
        } else {
            &reference["text"]
        };
        if text != &case.text[visit] {
            return Err(format!("unexpected browser state at {visit}").into());
        }
        for label in case.labels() {
            let item = control(page, label, case.tabs())?;
            let actual = &reference[label];
            for key in ["disabled", "focused"] {
                if !actual[key].is_boolean() || item[key] != actual[key] {
                    differences.push(format!("visit {visit} {label} {key}"));
                }
            }
        }
    }
    if case.id == "sample"
        && (pages[5]["requests"][0]["httpStatus"] != 503
            || pages[7]["requests"][0]["httpStatus"] != 200)
    {
        return Err("unexpected failure or recovery response".into());
    }
    Ok(differences)
}

fn valid_selection(selected: &Value, revision: &Value, visit: usize, source: &Value) -> bool {
    selected["status"] == "matched"
        && selected["source"]["status"] == "verified"
        && selected["source"]["location"]["file"] == "index.html"
        && source.is_string()
        && selected["source"]["sha256"] == *source
        && selected["selection"] == json!({"replay":"r0","revision":revision,"visit":visit})
}

fn row(
    spec: &Manifest,
    case: &Case,
    viewport: [u32; 2],
    dir: &Path,
    reference: &Value,
    source: &Value,
) -> Result<Value> {
    let graph = read(dir.join("graph.json"))?;
    let metrics = read(dir.join("graph-run.json"))?;
    let restored = read(dir.join("restored.json"))?;
    let receipt = read(dir.join("run.json"))?;
    let environment = &graph["environment"];
    let revision = &graph["revision"];
    if reference["viewport"] != json!(viewport)
        || reference["sheetSha256"] != spec.dashboard.offline_sheet["sha256"]
        || ["locale", "timezone", "seed", "fixedNow"]
            .iter()
            .any(|k| environment[k] != spec.environment[k])
        || environment["media"]["reducedMotion"] != spec.environment["reducedMotion"]
        || environment["width"].as_f64() != Some(viewport[0] as f64)
        || environment["height"].as_f64() != Some(viewport[1] as f64)
        || revision.as_str().is_none_or(|s| s.len() != 64)
        || *revision != receipt["revision"]
        || graph["sourceModelSha256"] != receipt["sourceSha256"]
        || receipt["graphSha256"] != digest(dir.join("graph.json"))?
        || receipt["retainedGraphBytes"] != fs::metadata(dir.join("graph.json"))?.len()
        || receipt["planSha256"] != digest(dir.join("plan.json"))?
        || receipt["modelSha256"] != digest(dir.join("model.json"))?
    {
        return Err("stale revision, visit, file or environment".into());
    }
    for (proof, expected) in [
        ("stale.json", "stale replay revision"),
        ("edited.json", "inconsistent exploration graph"),
    ] {
        let failure = read(dir.join(proof))?;
        if failure["visitResult"]["reason"] != expected
            || failure["status"] != "error"
            || failure["visitResult"]["status"] != "failed"
        {
            return Err("a modified path or stale build was accepted".into());
        }
    }
    let execution = &metrics["exploration"];
    let cold = read(dir.join("clean-run.json"))?;
    super::proof::metrics(&receipt, execution, case, &graph)?;
    let replay = &graph["replays"][0]["trace"]["replay"];
    if !restore::matched(&restored, replay)
        || !restore::verified(&cold, replay)
        || execution["attempts"] != 1
        || execution["repeatedPaths"] != 1
        || execution["failed"] != 0
        || execution["edges"] != case.transitions()
    {
        return Err("replay or repeat evidence is incomplete".into());
    }
    for (a, b) in [
        ("model.json", "clean.json"),
        ("replay-boxes.json", "clean-boxes.json"),
        ("replay-tree.json", "clean-tree.json"),
    ] {
        if digest(dir.join(a))? != digest(dir.join(b))? {
            return Err(format!("clean run differs at {a}").into());
        }
    }
    let observed = list(&reference[&case.id], "browser states")?;
    let counts = transition_counts(case, &graph)?;
    let differences = compare_visits(case, &graph, observed)?;
    let prior = restore::earlier(case, dir, &graph, observed, source)?;
    let model = screen::check(
        case,
        dir,
        observed,
        spec.layout_tolerance_css_px,
        &prior,
        replay,
    )?;
    let font = (!case.tabs()).then_some(&spec.catalog_web_font);
    let viewers = super::view::compare(dir, viewport, font)?;
    let matched = viewers["differences"] == json!([])
        && counts["matchedEdges"] == case.transitions()
        && counts["falsePositives"] == 0
        && counts["failures"] == 0
        && counts["missed"] == json!([])
        && differences.is_empty()
        && model["outsideTolerance"] == json!([]);
    Ok(json!({
        "caseId":case.key(viewport),"counts":counts,"accessibilityDifferences":differences,
        "model":model,"viewers":viewers,"matched":matched,"cost":execution,"run":receipt,
        "evidenceSha256":super::proof::evidence(dir)?,
    }))
}

pub(super) fn report(spec: &Manifest, directory: &Path) -> Result<Value> {
    let receipt = read(directory.join("inputs.json"))?;
    let inputs = super::proof::inputs(spec, directory, &receipt)?;
    let mut results = vec![];
    let mut saves = vec![];
    for viewport in spec.viewports {
        saves.push(super::saves::report(directory, viewport)?);
        let reference = read(directory.join(format!("reference-{}.json", viewport[0])))?;
        for case in &spec.cases {
            let id = case.key(viewport);
            let source = &receipt[if case.tabs() { "dashboard" } else { "catalog" }]["index.html"];
            let entry = row(
                spec,
                case,
                viewport,
                &directory.join(&id),
                &reference,
                source,
            )
            .unwrap_or_else(|error| json!({"caseId":id,"matched":false,"error":error.to_string()}));
            results.push(entry);
        }
    }
    let failed = results.iter().filter(|r| r["matched"] != true).count()
        + saves
            .iter()
            .filter(|row| row["measurements"]["missed"] != 0)
            .count();
    Ok(
        json!({"compared":results.len(), "failed":failed, "results":results,"saveToPaint":saves,
        "inputSha256":inputs,"input":receipt["specSha256"], "build":receipt["binarySha256"], "coverage":"unverified"}),
    )
}
