//! Run both viewport commands, then expand only the publicly declared state owners.
use super::{MODELS, evidence, list, model, projection, required, string, text};
use crate::{Result, VIEWPORTS, command, files};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

pub(super) fn timeout(count: u64, execute: bool) -> Duration {
    Duration::from_secs(if execute {
        count.saturating_mul(90).clamp(300, 900)
    } else {
        300
    })
}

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

pub(super) fn diagnostics(report: &Value, count: u64) -> Result {
    let e = &report["execution"];
    let counts = ["executed", "unverified", "staticFallback"]
        .map(|k| e[k].as_u64().filter(|n| *n < (1 << 53)));
    ensure!(
        matches!(counts,[Some(done),Some(unknown),Some(fallback)] if unknown<=done&&done+fallback==count),
        "Invalid Pages execution diagnostics"
    );
    Ok(())
}

struct Runner<'a> {
    binary: &'a str,
    home: &'a str,
    key: &'a str,
}
impl Runner<'_> {
    fn command(&self, input: &Path, output: &Path, [width, height]: [u32; 2]) -> Command {
        let mut cmd = Command::new(self.binary);
        cmd.args(["expand", "--all-screens"])
            .arg(input)
            .args([
                "--width",
                &width.to_string(),
                "--height",
                &height.to_string(),
                "--out",
            ])
            .arg(output)
            .args([
                "--scrollbar",
                "overlay",
                "--execute",
                "--execute-timeout-ms",
                "20000",
            ])
            .env("HOME", self.home)
            .env("DUI_OFFLINE", "1");
        cmd
    }

    fn run(
        &self,
        input: &Path,
        output: &Path,
        [width, height]: [u32; 2],
        count: u64,
        state: Option<&str>,
    ) -> Result {
        let mut cmd = self.command(input, output, [width, height]);
        let start = Instant::now();
        let deadline = timeout(count, true);
        let label = format!(
            "[pages-demo] expand {} {width}×{height} screens={count} execute=true",
            self.key
        );
        eprintln!("{label} timeoutMs={}", deadline.as_millis());
        let result = command::output(&mut cmd, deadline, 64 * 1024 * 1024);
        eprintln!("{label} elapsedMs={}", start.elapsed().as_millis());
        let report: Value =
            serde_json::from_str(&result.map_err(|e| format!("Failed to expand {label}: {e}"))?)?;
        ensure!(
            report["screens"] == count,
            "Failed to expand {label}: {report}"
        );
        if let Some(name) = state {
            ensure!(
                report["execution"]["executed"] == 1 && report["execution"]["staticFallback"] == 0,
                "State execution failed for {} {name}",
                self.key
            );
        } else {
            diagnostics(&report, count).map_err(|e| format!("{e} for {}", self.key))?;
        }
        eprintln!("{label} {}", report["execution"]);
        Ok(())
    }
}

pub(super) fn expand(
    key: &str,
    input: &Path,
    dest: &Path,
    home: &str,
    binary: &str,
    count: u64,
    states: bool,
) -> Result<Value> {
    let runner = Runner { binary, home, key };
    build(key, input, dest, home, count, states, |a, b, v, n, s| {
        runner.run(a, b, v, n, s)
    })
}

pub(super) fn build(
    key: &str,
    input: &Path,
    dest: &Path,
    home: &str,
    count: u64,
    states: bool,
    mut run: impl FnMut(&Path, &Path, [u32; 2], u64, Option<&str>) -> Result,
) -> Result<Value> {
    let dir = input.parent().ok_or("Missing run directory")?;
    let mut views = vec![];
    for (size, name) in VIEWPORTS.into_iter().zip(MODELS) {
        let output = dir.join(format!("pages-{name}"));
        run(input, &output, size, count, None)?;
        let model = projection::publish(
            &output,
            &dest.join(name),
            home,
            true,
            key == "locale-products",
        )?;
        if key == "shadcn-admin" {
            apps(&model)?
        }
        views.push(json!({"width":size[0],"height":size[1],"expandedModel":name}));
    }
    if states {
        let inputs: Value = files::json(&dir.join("source-inputs.json"))?;
        let public = files::json(&dest.join("source-inputs.json"))?;
        let source = files::json(input)?;
        for (state, screen) in owners(required(&source, "screens")?, &public, &inputs)? {
            let id = string(screen, "id")?;
            let private = tempfile::Builder::new().prefix("state-").tempdir_in(dir)?;
            let path = private.path();
            fs::copy(dir.join("snapshot.json"), path.join("snapshot.json"))?;
            let mut selected = inputs.clone();
            selected["defaultState"] = state.into();
            fs::write(
                path.join("source-inputs.json"),
                serde_json::to_vec(&selected)?,
            )?;
            let input = path.join("source-model.json");
            fs::write(
                &input,
                serde_json::to_vec(&model::prune(source.clone(), &[id.to_owned()])?)?,
            )?;
            for (view, size) in views.iter_mut().zip(VIEWPORTS) {
                let name = evidence::state_file(size[0].into(), state, id);
                let output = path.join(&name);
                run(&input, &output, size, 1, Some(state))?;
                state_screen(screen, &files::json(&output)?)?;
                let published = dest.join(&name);
                projection::publish(&output, &published, home, true, false)?;
                let bytes = files::read(&published)?;
                let digest = files::hex(&bytes);
                evidence::check_state_bytes(screen, &bytes, &digest)?;
                if view["stateModels"].is_null() {
                    view["stateModels"] = json!([])
                }
                view["stateModels"]
                    .as_array_mut()
                    .ok_or("Missing state models")?
                    .push(
                        json!({"state":state,"screenId":id,"expandedModel":name,"sha256":digest}),
                    );
            }
        }
    }
    if key == "locale-products" {
        projection::stage(dir, dest)?;
    }
    Ok(json!({"viewportModels":views,"expandedModel":MODELS[0]}))
}

#[test]
fn unknown_projects_execute_both_widths_without_retained_inputs() -> Result {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("source-model.json");
    let runner = Runner {
        home: "/home/fixture",
        binary: "dui",
        key: "future-project",
    };
    let mut seen = vec![];
    let result = build(
        runner.key,
        &input,
        dir.path(),
        runner.home,
        1,
        false,
        |source, output, size, count, state| {
            assert!(state.is_none());
            let cmd = runner.command(source, output, size);
            let args: Vec<_> = cmd
                .get_args()
                .map(|s| s.to_string_lossy().into_owned())
                .collect();
            assert!(args.iter().any(|s| s == "--execute"));
            assert!(args.iter().any(|s| s == "--all-screens"));
            seen.push(
                args.windows(2)
                    .find(|a| a[0] == "--width")
                    .ok_or("Missing width")?[1]
                    .clone(),
            );
            fs::write(
                output,
                br#"{"components":[],"screens":[],"environment":{"scrollbar":{"type":"overlay"}}}"#,
            )?;
            diagnostics(
                &json!({"execution":{"executed":0,"unverified":0,"staticFallback":1}}),
                count,
            )
        },
    )?;
    assert_eq!(seen, ["390", "1440"]);
    assert_eq!(result["expandedModel"], MODELS[0]);
    for bad in [
        json!(null),
        json!({"executed":0,"unverified":1,"staticFallback":1}),
        json!({"executed":1,"unverified":0,"staticFallback":1}),
        json!({"executed":1,"unverified":-1,"staticFallback":0}),
    ] {
        assert!(diagnostics(&json!({"screens":1,"execution":bad}), 1).is_err());
    }
    Ok(())
}
