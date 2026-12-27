//! Explicit, offline WPT execution through the shipped map/expand path.
//! A successful replay is evidence for these exact inputs only.
mod inputs;
mod project;
mod table;
#[cfg(test)]
mod tests;
mod worker;
use super::{Result, Source, Value, digest, json};
use crate::web_api::capture::{arg, binary_hash, cli, runtime_versions};
use crate::web_api::{Set, evidence};
use inputs::{HARNESS, Page};
use std::{env::consts, fs, path::Path};
use table::{Test, Tree};

const CELLS: [(u32, u32); 2] = [(390, 844), (1440, 920)];
const ORIGIN: &str = "https://dui.invalid";

#[derive(Clone, Copy)]
pub(super) enum Realm {
    Window,
    Worker,
}

fn check_run(
    e: &Value,
    app: &Path,
    project: &Path,
    page: &Page<'_>,
    (width, height): (u32, u32),
) -> Result<Option<u64>> {
    let href = format!("{ORIGIN}{}", page.route());
    if e["input"]["width"] != width
        || e["input"]["height"] != height
        || e["input"]["baseUrl"] != href
        || e["input"]["projectRoot"] != arg(project)?
        || e["input"]["root"] != arg(app)?
        || e["input"]["html"] != arg(&app.join(&page.route()[1..]))?
        || e["location"]["href"] != href
        || e["settledUrl"] != href
        || e["input"]["isSecureContext"] != true
        || e["settled"] != true
        || e["completedWithoutFatalError"] != true
        || !e.get("failure").is_some_and(Value::is_null)
        || !e.get("moduleError").is_some_and(Value::is_null)
        || ["errors", "uncaughtErrors", "reportedErrors", "loggedErrors"]
            .iter()
            .any(|&key| e[key] != json!([]))
    {
        return Err("unsettled, incomplete or unexpected WPT execution".into());
    }
    // The pinned page harness probes SharedWorker when choosing a message
    // port. This is a distinct capability gap even on a completed Worker run.
    let missing = &e["missingBrowserApis"];
    if *missing != json!([]) && !(page.entry.is_some() && *missing == json!(["SharedWorker"])) {
        return Err("missing or unexpected WPT browser API evidence".into());
    }
    let network = &e["network"];
    let scripts = &e["documentScripts"];
    if scripts["failures"] != json!([])
        || scripts
            .get("executedDeferredScriptCount")
            .is_some_and(|count| *count != 0)
        || network["pending"] != json!([])
        || network["failed"] != json!([])
    {
        return Err("failed or unfinished WPT scripts or resources".into());
    }
    if let Some(entry) = &page.entry {
        if scripts["executedExternalScriptCount"] != 1 || scripts["executedInlineScriptCount"] != 1
        {
            return Err("unexpected WPT worker document scripts".into());
        }
        return entry.check_host(network, app, page).map(Some);
    }
    let files = [HARNESS, &page.source.source].map(|path| {
        json!({"type":"script","source":"local-file","url":format!("{ORIGIN}/{path}"),"file":app.join(path)})
    });
    if scripts["executedExternalScriptCount"] != 2
        || scripts["executedInlineScriptCount"] != 0
        || network
            .get("workers")
            .is_some_and(|workers| *workers != json!([]))
        || network["answered"] != json!(files)
    {
        return Err("WPT script or resource evidence differs".into());
    }
    Ok(None)
}

fn check_expansion(run: &Value, report: &Value, component: &str, output: &Path) -> Result {
    let execution = &run["execution"];
    let metrics = &execution["evidence"];
    let repeat = &metrics["secondRun"];
    if run["status"] != "ok"
        || run["component"] != component
        || run["output"] != arg(output)?
        || execution["status"] != "executed"
        || !execution.get("verification").is_some_and(Value::is_null)
        || report.get("metrics") != Some(metrics)
        || report.get("secondRun") != Some(repeat)
        || repeat["same"] != true
        || !repeat.get("difference").is_some_and(Value::is_null)
    {
        return Err("WPT requires a complete, agreeing repeat execution".into());
    }
    Ok(())
}

fn check_model(model: &Value, execution: &Value) -> Result {
    let document = &model["executedDocument"];
    let determinism = &execution["determinism"];
    let root = execution["input"]["root"]
        .as_str()
        .ok_or("missing WPT root")?;
    let served = url::Url::from_directory_path(root).map_err(|_| "invalid WPT root")?;
    // These pinned, self-contained pages produce only the replacement and
    // evidence diagnostics. A new warning must be reviewed before counting.
    let diagnostics = model["diagnostics"]
        .as_array()
        .ok_or("missing WPT diagnostics")?;
    if diagnostics.len() != 2
        || !["browserless-execution", "browserless-execution-evidence"]
            .iter()
            .all(|&code| diagnostics.iter().any(|d| d["code"] == code))
    {
        return Err("missing or unexpected WPT execution diagnostic".into());
    }
    if model["environment"]["language"] != "en-US"
        || document["url"] != execution["settledUrl"]
        || document["servedRoot"] != served.as_str()
        || document["determinism"] != *determinism
        || determinism["locale"] != "en-US"
        || determinism["timezone"] != "UTC"
        || ["fixedNow", "seed"].iter().any(|&field| {
            !determinism[field].is_u64() || determinism[field] != execution["input"][field]
        })
    {
        return Err("materialized WPT environment or URL differs from execution".into());
    }
    Ok(())
}

fn read_evidence(path: &Path) -> Result<Value> {
    Ok(evidence::from_str(&fs::read_to_string(path)?)?)
}

fn observe(
    dir: &Path,
    app: &Path,
    project: &Path,
    model: &Path,
    page: &Page<'_>,
    cell: (u32, u32),
    details: &mut Value,
) -> Result<Vec<Test>> {
    fs::create_dir(dir)?;
    let (width, height) = cell;
    let relative = &page.route()[1..];
    let component = format!("{relative}#document");
    let expanded = dir.join("model.json");
    let report = dir.join("execution.json");
    let run = cli(
        dir,
        "expand",
        &[
            "expand",
            arg(model)?,
            "--component",
            &component,
            "--execute",
            "--execute-root",
            arg(app)?,
            "--execute-html",
            arg(&app.join(relative))?,
            "--execute-route",
            page.route(),
            "--execute-base-url",
            &format!("{ORIGIN}{}", page.route()),
            "--width",
            &width.to_string(),
            "--height",
            &height.to_string(),
            "--language",
            "en-US",
            "--out",
            arg(&expanded)?,
            "--execution-report",
            arg(&report)?,
        ],
    );
    // Even a nonzero expansion can leave a report. Keep its capability
    // gaps, but require a successful command before using any results.
    let execution = read_evidence(&report);
    if page.entry.is_some()
        && let Ok(execution) = &execution
    {
        details["missingBrowserApis"] = execution["missingBrowserApis"].clone();
    }
    let run = run?;
    let execution = execution?;
    check_expansion(&run, &execution, &component, &expanded)?;
    let sent = check_run(&execution, app, project, page, cell)?;
    let tests = Tree::Execution.read_document(&execution["tree"], page)?;
    let model = read_evidence(&expanded)?;
    check_model(&model, &execution)?;
    let [only] = model["components"]
        .as_array()
        .ok_or("missing WPT components")?
        .as_slice()
    else {
        return Err("expected one materialized WPT document".into());
    };
    if only["id"] != component || Tree::Model.read_document(&only["root"], page)? != tests {
        return Err("materialized WPT results differ from execution".into());
    }
    if let Some(sent) = sent {
        worker::reconcile(&execution["tree"], &only["root"], sent, &tests)?;
        details["workerMessages"] = json!(sent);
    }
    Ok(tests)
}

pub(super) fn run(sources: &[Source], root: &Path, output: &Path, realm: Realm) -> Result<Value> {
    let name = match realm {
        Realm::Window => "window",
        Realm::Worker => "worker",
    };
    let dir = output.canonicalize()?;
    let app = dir.join("wpt-app");
    let pages = inputs::stage(sources, root, &app, realm)?;
    let hash = binary_hash()?;
    let runtime = runtime_versions()?;
    let version = cli(&dir, "version", &["--version"])?;
    let map = cli(&dir, "map", &["map", arg(&app)?])?;
    if version["name"] != "dui"
        || version["version"].as_str().is_none_or(str::is_empty)
        || map["snapshot"]["duiVersion"] != version["version"]
        || !map.get("browser").is_some_and(Value::is_null)
    {
        return Err("unexpected WPT map or CLI revision".into());
    }
    let archive = Path::new(map["output"].as_str().ok_or("missing WPT map output")?);
    let project = project::validate(&app, archive, &map["snapshot"])?;
    let model = archive.join("source-model.json");
    let (mut observed, mut failed, mut incomplete) = (0, 0, 0);
    let mut results = vec![];
    let mut missing = Set::new();
    for (i, page) in pages.iter().enumerate() {
        let mut runs = vec![];
        for (width, height) in CELLS {
            let path = format!("{name}-{i:03}-{width}");
            let mut run = json!({"width":width,"height":height,"artifacts":path});
            match observe(
                &dir.join(&path),
                &app,
                &project,
                &model,
                page,
                (width, height),
                &mut run,
            ) {
                Ok(tests) => {
                    observed += tests.len();
                    failed += tests.iter().filter(|test| test.status != "Pass").count();
                    run["status"] = json!("observed");
                    run["tests"] = json!(tests);
                }
                Err(err) => {
                    incomplete += 1;
                    run["status"] = json!("inconclusive");
                    run["reason"] = json!(err.to_string());
                }
            }
            if let Some(apis) = run["missingBrowserApis"].as_array() {
                missing.extend(apis.iter().filter_map(Value::as_str).map(str::to_owned));
            }
            eprintln!(
                "{} {width}: {}",
                page.route(),
                run.get("reason").unwrap_or(&run["status"])
            );
            runs.push(run);
        }
        let mut case = json!({
            "source":page.source.source,"gitBlob":page.source.git_blob,"sourceSha256":page.expected.sha256,
            "wrapperSha256":digest(page.wrapper.as_bytes()),
            "expectedSubtests":page.expected.subtests,"namesSha256":page.expected.names_sha256,"runs":runs
        });
        if let Some(entry) = &page.entry {
            case["dedicatedWorker"] = json!({"url":page.worker,"script":format!("/{}",entry.path),
                "scriptSha256":digest(entry.script.as_bytes())});
            case["window"] = json!({"url":page.window,"status":"unmeasured"});
        } else {
            case["window"] = json!(page.window);
            case["dedicatedWorker"] = json!({"url":page.worker,"status":"unmeasured","issue":2078});
        }
        results.push(case);
    }
    inputs::verify_staged(&pages, &app)?;
    project::validate(&app, archive, &map["snapshot"])?;
    if binary_hash()? != hash || runtime_versions()? != runtime {
        return Err("dui or its runtime changed during WPT replay".into());
    }
    let plan = evidence::from_str(inputs::PLAN)?;
    let mut summary = json!({
        "version":1,"dui":version,"duiSha256":hash,"origin":ORIGIN,
        "host":{"nodeOnPath":runtime.0,"v8":runtime.1,"os":consts::OS,"arch":consts::ARCH},
        "wpt":plan["commit"],"testharnessSha256":plan["testharnessSha256"],"planSha256":digest(inputs::PLAN.as_bytes()),
        "viewports":CELLS,"expectedPerViewport":pages.iter().map(|p|p.expected.subtests).sum::<usize>(),
        "observedAcrossViewports":observed,"nonPassingAcrossViewports":failed,"inconclusiveRuns":incomplete,
        "supportDenominator":null,"qualification":"blocked"
    });
    match realm {
        Realm::Window => {
            summary["windowSources"] = json!(pages.len());
            summary["unmeasuredWorkerRoutes"] = json!(pages.len());
        }
        Realm::Worker => {
            summary["workerSources"] = json!(pages.len());
            summary["unmeasuredWindowRoutes"] = json!(pages.len());
            summary["missingBrowserApis"] = json!(missing);
        }
    }
    let result = json!({"summary":summary,"cases":results});
    let file = format!("wpt-{name}.json");
    fs::write(dir.join(&file), serde_json::to_vec_pretty(&result)?)?;
    if incomplete > 0 || failed > 0 {
        return Err(format!(
            "{incomplete} inconclusive {name} runs, {failed} non-passing subtests, see {file}"
        )
        .into());
    }
    Ok(summary)
}
