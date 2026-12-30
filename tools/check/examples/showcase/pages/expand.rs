//! Expand the screens of a run at both sizes, and the states that its public inputs declare.
use super::{MODELS, evidence, list, model, projection, required, string, text};
use crate::{Result, VIEWPORTS, command, files};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

/// CPU time one screen may use. The heaviest showcase screen needs about the default of the CLI,
/// so slower machines crossed that.
const SCREEN_EXECUTION_MS: &str = "20000";
const REPORT_LIMIT: u64 = 64 * 1024 * 1024;

/// The CLI under test and the home it runs in.
#[derive(Clone, Copy)]
pub(super) struct Dui<'a> {
    pub binary: &'a Path,
    pub home: &'a str,
}

/// Every retained screen either ran or fell back. Only a screen that ran can be unverified.
pub(super) fn diagnostics(report: &Value, screens: usize) -> Result {
    let count = |key: &str| report["execution"][key].as_u64();
    let complete = count("executed")
        .zip(count("unverified"))
        .zip(count("staticFallback"))
        .is_some_and(|((executed, unverified), fallback)| {
            unverified <= executed && executed.checked_add(fallback) == Some(screens as u64)
        });
    ensure!(complete, "Invalid Pages execution diagnostics");
    Ok(())
}

/// The CLI runs the screens of one viewport one after another. This deadline for all of them does
/// not change the limits of a single run.
pub(super) fn deadline(screens: usize) -> Duration {
    Duration::from_secs((screens as u64).saturating_mul(90).clamp(300, 900))
}

impl Dui<'_> {
    pub(super) fn expansion(
        self,
        input: &Path,
        output: &Path,
        [width, height]: [u32; 2],
    ) -> Command {
        let mut command = Command::new(self.binary);
        command
            .args(["expand", "--all-screens"])
            .arg(input)
            .args(["--width", &width.to_string()])
            .args(["--height", &height.to_string()])
            .arg("--out")
            .arg(output)
            .args(["--scrollbar", "overlay", "--execute"])
            .args(["--execute-timeout-ms", SCREEN_EXECUTION_MS])
            .env("HOME", self.home)
            .env("DUI_OFFLINE", "1");
        command
    }

    fn expand(
        self,
        name: &str,
        input: &Path,
        output: &Path,
        size: [u32; 2],
        screens: usize,
    ) -> Result<Value> {
        let [width, height] = size;
        let started = Instant::now();
        let reply = command::output(
            &mut self.expansion(input, output, size),
            deadline(screens),
            REPORT_LIMIT,
        )
        .map_err(|error| format!("Failed to expand {name} at {width}×{height}: {error}"))?;
        let report: Value = serde_json::from_str(&reply)?;
        ensure!(
            report["screens"] == screens,
            "Failed to expand {name} at {width}×{height}: {reply}"
        );
        eprintln!(
            "[pages-demo] {name} {width}×{height} screens={screens} elapsedMs={} {}",
            started.elapsed().as_millis(),
            report["execution"]
        );
        Ok(report)
    }
}

/// Expands every screen at both sizes and publishes the results. Returns their graph entries.
pub(super) fn viewports(
    dui: Dui<'_>,
    input: &Path,
    destination: &Path,
    products: bool,
) -> Result<Vec<Value>> {
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Missing archive name")?;
    let run = input.parent().ok_or("Missing run directory")?;
    let screens = required(&files::json(input)?, "screens")?.len();
    ensure!(screens > 0, "The model of {name} has no screens");
    let mut models = vec![];
    for (size, file) in VIEWPORTS.into_iter().zip(MODELS) {
        let output = run.join(format!("pages-{file}"));
        let report = dui.expand(name, input, &output, size, screens)?;
        diagnostics(&report, screens).map_err(|error| format!("{name}: {error}"))?;
        let published = destination.join(file);
        projection::publish(&output, &published, dui.home, [true, products], |model| {
            if name == "shadcn-admin" {
                apps(model).map_err(|error| format!("{name}/{file}: {error}"))?;
            }
            Ok(())
        })?;
        models.push(json!({"width":size[0],"height":size[1],"expandedModel":file}));
    }
    Ok(models)
}

/// Expands the declared states of a project and adds them to its viewport entries.
pub(super) fn states(
    dui: Dui<'_>,
    input: &Path,
    destination: &Path,
    models: &mut [Value],
) -> Result {
    const INPUTS: &str = "source-inputs.json";
    let run = input.parent().ok_or("Missing run directory")?;
    let inputs: Value = files::json(&run.join(INPUTS))?;
    let public: Value = files::json(&destination.join(INPUTS))?;
    let source: Value = files::json(input)?;
    for (state, screen) in owners(required(&source, "screens")?, &public, &inputs)? {
        let id = string(screen, "id")?;
        let private = tempfile::Builder::new().prefix("state-").tempdir_in(run)?;
        let private = private.path();
        fs::copy(run.join("snapshot.json"), private.join("snapshot.json"))?;
        let mut selected = inputs.clone();
        selected["defaultState"] = state.into();
        fs::write(private.join(INPUTS), serde_json::to_vec(&selected)?)?;
        let input = private.join("source-model.json");
        let pruned = model::prune(source.clone(), &[id.to_owned()])?;
        fs::write(&input, serde_json::to_vec(&pruned)?)?;
        for (entry, size) in models.iter_mut().zip(VIEWPORTS) {
            let file = evidence::state_file(size[0].into(), state, id);
            let output = private.join(&file);
            let report = dui.expand(state, &input, &output, size, 1)?;
            ensure!(
                report["execution"]["executed"] == 1 && report["execution"]["staticFallback"] == 0,
                "State execution failed for {state}"
            );
            state_screen(screen, &files::json(&output)?)?;
            let published = destination.join(&file);
            projection::publish(&output, &published, dui.home, [true, false], |_| Ok(()))?;
            let bytes = files::read(&published)?;
            let sha256 = files::hex(&bytes);
            evidence::check_state_bytes(screen, &bytes, &sha256)?;
            if entry["stateModels"].is_null() {
                entry["stateModels"] = json!([]);
            }
            entry["stateModels"]
                .as_array_mut()
                .ok_or("Invalid state models")?
                .push(json!({"state":state,"screenId":id,"expandedModel":file,"sha256":sha256}));
        }
    }
    Ok(())
}

/// Regression evidence for one pinned project. Only the root that the viewer loads counts, since
/// the static slots also contain every integration name.
pub(super) fn apps(model: &Value) -> Result {
    fn visit<'a>(v: &'a Value, filters: &mut Vec<&'a str>, words: &mut Vec<&'a str>) {
        if v["props"]["role"]["value"] == "combobox" {
            filters.push(text(&v["props"]["aria-expanded"], "value"))
        }
        words.extend(
            list(v, "parts")
                .iter()
                .filter(|p| p["kind"] == "literal")
                .map(|p| text(p, "value")),
        );
        for child in list(v, "children") {
            visit(child, filters, words)
        }
    }
    let screens = required(model, "screens")?;
    ensure!(screens.len() == 12, "Expected twelve app screens");
    let mut apps = None;
    for screen in screens {
        let root = &required(model, "components")?
            .iter()
            .find(|c| c["id"] == screen["component"])
            .ok_or("Missing app root")?["root"];
        ensure!(
            text(&root["location"], "file").starts_with("browserless-dom-"),
            "static fallback {}",
            screen["route"]
        );
        if screen["route"] == "/apps" {
            apps = Some(root)
        }
    }
    let (mut filters, mut words) = (vec![], vec![]);
    visit(apps.ok_or("missing /apps")?, &mut filters, &mut words);
    ensure!(filters == ["false", "false"], "/apps filters");
    ensure!(
        words.contains(&"Here's a list of your apps for the integration!"),
        "/apps intro"
    );
    ensure!(
        words
            .into_iter()
            .filter(|s| matches!(*s, "Connect" | "Connected"))
            .count()
            == 15,
        "/apps integrations"
    );
    Ok(())
}

/// The one screen that each declared state changes. Only names and slots of the public archive may
/// select a state. Its execution inputs stay in the private run.
pub(super) fn owners<'a>(
    screens: &'a [Value],
    public: &'a Value,
    inputs: &Value,
) -> Result<Vec<(&'a str, &'a Value)>> {
    ensure!(
        inputs["defaultState"] == public["defaultState"],
        "Default state mismatch"
    );
    let mut result = vec![];
    for (state, values) in public["states"].as_object().ok_or("Missing states")? {
        if public["defaultState"] == *state {
            continue;
        }
        let private = inputs["states"]
            .get(state)
            .ok_or("Missing private execution state")?;
        ensure!(
            private.get("slots") == values.get("slots"),
            "State slot mismatch"
        );
        let slots = values["slots"].as_object().ok_or("Missing state slots")?;
        let mut matches = screens.iter().filter(|s| {
            !slots.is_empty()
                && slots
                    .keys()
                    .all(|slot| slot.starts_with(&format!("{}.", text(s, "component"))))
        });
        let owner = matches
            .next()
            .filter(|_| matches.next().is_none())
            .ok_or("Missing or ambiguous state owner")?;
        result.push((state.as_str(), owner));
    }
    Ok(result)
}

pub(super) fn state_screen(screen: &Value, model: &Value) -> Result {
    let [actual] = required(model, "screens")? else {
        return Err("Expected one state screen".into());
    };
    ensure!(
        ["id", "component", "route"]
            .iter()
            .all(|k| screen.get(*k) == actual.get(*k)),
        "State screen mismatch"
    );
    let id = string(screen, "id")?;
    let proof = list(model, "diagnostics");
    ensure!(
        !proof.iter().any(|d| d["code"] == "execution-failed")
            && proof
                .iter()
                .filter(|d| d["message"] == format!("{id}: executed")
                    || d["message"] == format!("{id}: executed, unverified"))
                .count()
                == 1,
        "Missing state execution"
    );
    Ok(())
}
