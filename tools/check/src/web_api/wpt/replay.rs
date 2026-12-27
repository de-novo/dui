//! Explicit, offline WPT Window execution through the shipped map/expand path.
//! A successful replay is evidence for these exact inputs only.
mod inputs;
mod table;
#[cfg(test)]
mod tests;
use super::{Result, Source, Value, digest, json};
use crate::web_api::capture::{arg, binary_hash, cli, runtime_versions};
use crate::web_api::evidence;
use inputs::{HARNESS, Page};
use std::{env::consts, fs, path::Path};
use table::{Test, Tree};

const CELLS: [(u32, u32); 2] = [(390, 844), (1440, 920)];
const ORIGIN: &str = "https://dui.invalid";

fn check_run(e: &Value, app: &Path, page: &Page<'_>, (width, height): (u32, u32)) -> Result {
    let href = format!("{ORIGIN}{}", page.window);
    if e["input"]["width"] != width
        || e["input"]["height"] != height
        || e["input"]["baseUrl"] != href
        || e["input"]["root"].as_str().map(Path::new) != Some(app)
        || e["input"]["html"].as_str().map(Path::new) != Some(&app.join(&page.window[1..]))
        || e["location"]["href"] != href
        || e["settledUrl"] != href
        || e["input"]["isSecureContext"] != true
        || e["settled"] != true
        || e["completedWithoutFatalError"] != true
        || !e.get("failure").is_some_and(Value::is_null)
        || !e.get("moduleError").is_some_and(Value::is_null)
        || [
            "errors",
            "uncaughtErrors",
            "reportedErrors",
            "loggedErrors",
            "missingBrowserApis",
        ]
        .iter()
        .any(|&key| e[key] != json!([]))
    {
        return Err("unsettled, incomplete or unexpected WPT execution".into());
    }
    let network = &e["network"];
    let scripts = &e["documentScripts"];
    let files = [HARNESS, &page.source.source];
    let answered = network["answered"]
        .as_array()
        .ok_or("missing WPT resources")?;
    if scripts["executedExternalScriptCount"] != 2
        || scripts["executedInlineScriptCount"] != 0
        || scripts["failures"] != json!([])
        || network["pending"] != json!([])
        || network["failed"] != json!([])
        || answered.len() != files.len()
        || answered.iter().zip(files).any(|(item, path)| {
            item["type"] != "script"
                || item["source"] != "local-file"
                || item["url"] != format!("{ORIGIN}/{path}")
                || item["file"].as_str().map(Path::new) != Some(&app.join(path))
        })
    {
        return Err("WPT script or resource evidence differs".into());
    }
    Ok(())
}

fn check_expansion(run: &Value, report: &Value, component: &str, output: &Path) -> Result {
    let execution = &run["execution"];
    let metrics = &execution["evidence"];
    let repeat = &metrics["secondRun"];
    if run["status"] != "ok"
        || run["component"] != component
        || run["output"].as_str().map(Path::new) != Some(output)
        || execution["status"] != "executed"
        || !execution.get("verification").is_some_and(Value::is_null)
        || report.get("metrics") != Some(metrics)
        || report.get("secondRun") != Some(repeat)
        || repeat["same"] != true
        || !repeat.get("difference").is_some_and(Value::is_null)
    {
        return Err("WPT Window requires a complete, agreeing repeat execution".into());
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

fn observe(
    dir: &Path,
    app: &Path,
    model: &Path,
    page: &Page<'_>,
    cell: (u32, u32),
) -> Result<Vec<Test>> {
    fs::create_dir(dir)?;
    let (width, height) = cell;
    let relative = &page.window[1..];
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
            &page.window,
            "--execute-base-url",
            &format!("{ORIGIN}{}", page.window),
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
    )?;
    let execution = evidence::from_str(&fs::read_to_string(report)?)?;
    check_expansion(&run, &execution, &component, &expanded)?;
    check_run(&execution, app, page, cell)?;
    let tests = Tree::Execution.read(&execution["tree"], &page.expected)?;
    let model = evidence::from_str(&fs::read_to_string(expanded)?)?;
    check_model(&model, &execution)?;
    let [only] = model["components"]
        .as_array()
        .ok_or("missing WPT components")?
        .as_slice()
    else {
        return Err("expected one materialized WPT document".into());
    };
    if only["id"] != component || Tree::Model.read(&only["root"], &page.expected)? != tests {
        return Err("materialized WPT results differ from execution".into());
    }
    Ok(tests)
}

pub(in crate::web_api) fn run(sources: &[Source], root: &Path, output: &Path) -> Result<Value> {
    let dir = output.canonicalize()?;
    let app = dir.join("wpt-app");
    let pages = inputs::stage(sources, root, &app)?;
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
    let model = Path::new(map["output"].as_str().ok_or("missing WPT map output")?)
        .join("source-model.json");
    let (mut observed, mut failed, mut incomplete) = (0, 0, 0);
    let mut results = vec![];
    for (i, page) in pages.iter().enumerate() {
        let mut runs = vec![];
        for (width, height) in CELLS {
            let path = format!("window-{i:03}-{width}");
            let mut run = json!({"width":width,"height":height,"artifacts":path});
            match observe(&dir.join(&path), &app, &model, page, (width, height)) {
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
            eprintln!(
                "{} {width}: {}",
                page.window,
                run.get("reason").unwrap_or(&run["status"])
            );
            runs.push(run);
        }
        results.push(json!({
            "source":page.source.source,"gitBlob":page.source.git_blob,"sourceSha256":page.expected.sha256,
            "window":page.window,"wrapperSha256":digest(page.wrapper.as_bytes()),
            "expectedSubtests":page.expected.subtests,"namesSha256":page.expected.names_sha256,"runs":runs,
            "dedicatedWorker":{"url":page.worker,"status":"unmeasured","issue":2078}
        }));
    }
    inputs::verify_staged(&pages, &app)?;
    if binary_hash()? != hash || runtime_versions()? != runtime {
        return Err("dui or its runtime changed during WPT replay".into());
    }
    let plan = evidence::from_str(inputs::PLAN)?;
    let summary = json!({
        "version":1,"dui":version,"duiSha256":hash,"origin":ORIGIN,
        "host":{"nodeOnPath":runtime.0,"v8":runtime.1,"os":consts::OS,"arch":consts::ARCH},
        "wpt":plan["commit"],"testharnessSha256":plan["testharnessSha256"],"planSha256":digest(inputs::PLAN.as_bytes()),
        "windowSources":pages.len(),"viewports":CELLS,"expectedPerViewport":pages.iter().map(|p|p.expected.subtests).sum::<usize>(),
        "observedAcrossViewports":observed,"nonPassingAcrossViewports":failed,"inconclusiveRuns":incomplete,
        "unmeasuredWorkerRoutes":pages.len(),"supportDenominator":null,"qualification":"blocked"
    });
    let result = json!({"summary":summary,"cases":results});
    fs::write(
        dir.join("wpt-window.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    if incomplete > 0 || failed > 0 {
        return Err(format!("{incomplete} inconclusive Window runs, {failed} non-passing subtests, see wpt-window.json").into());
    }
    Ok(summary)
}
