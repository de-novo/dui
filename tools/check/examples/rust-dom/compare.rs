//! Runs `dui expand` twice, with the shipped document worker and with the trial, and compares the
//! models. This program takes the place of `node` for `dui expand`, so nothing in dui changes.
use crate::{Result, entry};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

const STAND_IN: &str = "DUI_RUST_DOM_STAND_IN";
/// The place that the screen starts from. A click then leads to the screen that is expanded.
const START: &str = "https://dui.local/workspace";

/// What to expand. The click starts at `START`, for both documents.
pub struct Screen<'a> {
    pub component: &'a str,
    pub click: Option<&'a str>,
}

fn after<'a>(arguments: &'a [String], name: &str) -> Option<&'a str> {
    let at = arguments.iter().position(|argument| argument == name)?;
    arguments.get(at + 1).map(String::as_str)
}
fn elements<'a>(node: &'a Value, parent_is_shell: bool, all: &mut Vec<(&'a Value, bool)>) {
    if node["kind"] == "element" {
        all.push((node, parent_is_shell));
        let shell = node["provenance"]["label"] == "html-shell";
        for child in node["children"].as_array().into_iter().flatten() {
            elements(child, shell, all);
        }
    }
}
fn say_file(node: &mut Value, html: &str) {
    if node["provenance"]["label"] == "html-shell" {
        node["provenance"]["confidence"] = "high".into();
        node["provenance"]["detail"] = html.into();
    }
    for child in node["children"].as_array_mut().into_iter().flatten() {
        say_file(child, html);
    }
}

/// The report of the trial in the form of the document worker. What the trial does not observe is
/// absent.
fn evidence(mut report: Value, root: &str, html: &str) -> Result<Value> {
    let mut tree = report["tree"].take();
    say_file(&mut tree, html);
    let mut all = Vec::new();
    elements(&tree, false, &mut all);
    let body = |node: &Value| {
        let path = node["xpath"].as_str().unwrap_or_default();
        path.starts_with("/html[1]/body[1]/")
    };
    let shell = |node: &Value| node["provenance"]["label"] == "html-shell";
    let count = |found: &dyn Fn(&Value) -> bool| all.iter().filter(|(node, _)| found(node)).count();
    let added = all.iter().filter(|(node, parent)| *parent && !shell(node));
    let added: Vec<_> = added
        .map(|(node, _)| {
            let path = node["xpath"].as_str().unwrap_or_default();
            json!({
                "tag": node["tag"], "xpath": path, "provenance": node["provenance"],
                "parentXpath": path.rsplit_once('/').map(|(parent, _)| parent),
                "parentWasShell": true, "parentInitiallyEmpty": true,
                "parentInitialMarkupReplaced": false, "presentAtSettle": true,
            })
        })
        .collect();
    let mut sheets = Vec::new();
    let mut modules = Vec::new();
    for (node, _) in &all {
        let attributes = &node["attributes"];
        if let (Some("link"), Some("stylesheet"), Some(href)) = (
            node["tag"].as_str(),
            attributes["rel"].as_str(),
            attributes["href"].as_str(),
        ) {
            let file = format!("{root}{href}");
            sheets.push(json!({
                "order": sheets.len(), "kind": "link", "href": href,
                "resolvedHref": format!("https://dui.local{href}"), "ownerXpath": node["xpath"],
                "media": "", "disabled": false, "initial": true, "initialHref": href,
                "initialBaseURI": "https://dui.local/", "initialOwnerCount": 1,
                "runtimeModified": false, "status": "readable", "source": "local-file",
                "cssText": fs::read_to_string(&file)?, "file": file,
            }));
        }
        if let (Some("script"), Some(src)) = (node["tag"].as_str(), attributes["src"].as_str()) {
            modules.push(format!("{root}{src}"));
        }
    }
    let read = |kind: &str, file: &str| -> Result<Value> {
        let digest = Sha256::digest(fs::read(file)?);
        let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let relative = if kind == "html" {
            ""
        } else {
            &file[root.len() + 1..]
        };
        Ok(json!({"kind": kind, "relative": relative, "sha256": digest}))
    };
    let mut reads = vec![read("html", html)?];
    for sheet in &sheets {
        reads.push(read("asset", sheet["file"].as_str().unwrap_or_default())?);
    }
    for module in &modules {
        reads.push(read("asset", module)?);
    }
    Ok(json!({
        "artifactReads": reads, "metrics": {"elementCount": all.len()},
        "settledUrl": report["location"]["href"], "location": report["location"],
        "settled": true, "completedWithoutFatalError": true, "modules": modules,
        "mount": {
            "initialBodyElementCount": count(&|n| body(n) && shell(n)),
            "finalBodyElementCount": count(&body), "moduleScriptCount": modules.len(),
            "addedBodyElementCount": added.len(), "clientMounted": !added.is_empty(),
            "addedElements": added,
        },
        "stylesheets": sheets, "tree": tree,
    }))
}

/// Runs in the place of `node`. None if this process is no stand-in.
pub fn stand_in() -> Option<Result> {
    let plan = env::var(STAND_IN).ok()?;
    let mut arguments: Vec<_> = env::args().skip(1).collect();
    Some((|| {
        let plan: Value = serde_json::from_str(&plan)?;
        let text = |name: &str| plan[name].as_str().unwrap_or_default();
        let click = plan["click"].as_str();
        let run = after(&arguments, "--out").map(str::to_owned);
        if let (Some(out), true) = (&run, plan["trial"] == true) {
            let html = after(&arguments, "--html").ok_or("no document")?;
            let root = after(&arguments, "--root").ok_or("no root")?;
            let state = after(&arguments, "--state-json").ok_or("no state")?;
            let state: Value = serde_json::from_slice(&fs::read(state)?)?;
            let session = state["environment"]["sessionStorage"].to_string();
            let url = match click {
                Some(_) => START,
                None => after(&arguments, "--base-url").ok_or("no address")?,
            };
            let mut node = entry(text("node"), Path::new(text("wasm")), root, url);
            let status = node.args([&session, out]).args(click).status()?;
            status.success().then_some(()).ok_or("the trial failed")?;
            let shown = click.map_or(out.clone(), |_| format!("{out}.click"));
            let report = serde_json::from_slice(&fs::read(shown)?)?;
            fs::write(out, serde_json::to_vec(&evidence(report, root, html)?)?)?;
            return Ok(());
        }
        if let (Some(_), Some(click)) = (&run, click) {
            // The worker's own replay, from the same start.
            let state = after(&arguments, "--state-json").ok_or("no state")?;
            let mut plan: Value = serde_json::from_slice(&fs::read(state)?)?;
            plan["_duiReplay"] = json!({"initialState": "default", "plan": {"id": "click", "steps": [
                {"kind": "click", "scoped": true, "targetId": format!("{click}~1")}
            ]}});
            fs::write(state, serde_json::to_vec(&plan)?)?;
            let at = arguments
                .iter()
                .position(|argument| argument == "--base-url");
            arguments[at.ok_or("no address")? + 1] = START.into();
        }
        let status = Command::new(text("node")).args(&arguments).status()?;
        if !status.success() {
            return Err(format!("node: {status}").into());
        }
        if let (Some(out), Some(_)) = (&run, click) {
            // dui asked for a page without a replay.
            let mut report: Value = serde_json::from_slice(&fs::read(out)?)?;
            report
                .as_object_mut()
                .ok_or("a report")?
                .remove("replayFacts");
            fs::write(out, serde_json::to_vec(&report)?)?;
        }
        Ok(())
    })())
}

/// The model of one screen. `home` has the project map and no earlier expansion.
fn model(
    dui: &Path,
    home: &Path,
    map: &Path,
    root: &Path,
    screen: &Screen,
    wasm: Option<&Path>,
) -> Result<Value> {
    let work = tempfile::tempdir()?;
    let node = String::from_utf8(Command::new("which").arg("node").output()?.stdout)?;
    let plan = json!({
        "node": node.trim(), "click": screen.click, "trial": wasm.is_some(), "wasm": wasm,
    });
    // dui clears the environment of the worker, so a script sets the plan again.
    let script = format!(
        "#!/bin/sh\n{STAND_IN}='{plan}' exec '{}' \"$@\"\n",
        env::current_exe()?.display()
    );
    let shim = work.path().join("node");
    fs::write(&shim, script)?;
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o755))?;
    let inputs = work.path().join("inputs.json");
    let key = "remix-router-transitions";
    let state = json!({
        "execution": {"artifactRoot": root, "sessionStorage": {key: "{}"}},
        "provenance": {"execution": {"sessionStorage": {key: "trial"}}},
    });
    let states = json!({"defaultState": "default", "states": {"default": state}});
    fs::write(&inputs, serde_json::to_vec(&states)?)?;
    let path = env::var_os("PATH").unwrap_or_default();
    let paths = [work.path().to_owned()]
        .into_iter()
        .chain(env::split_paths(&path));
    let out = work.path().join("model.json");
    let run = Command::new(dui)
        .current_dir(root.parent().ok_or("the root of a project")?)
        .env("HOME", home)
        .env("PATH", env::join_paths(paths)?)
        .args(["--offline", "expand"])
        .arg(map)
        .args([
            "--component",
            screen.component,
            "--execute",
            "--width",
            "1440",
            "--height",
            "920",
        ])
        .arg("--inputs")
        .arg(&inputs)
        .arg("--out")
        .arg(&out)
        .output()?;
    let said: Value = serde_json::from_slice(&run.stdout).unwrap_or_default();
    if said["execution"]["status"] != "executed" {
        let error = String::from_utf8_lossy(&run.stderr);
        return Err(format!(
            "dui expand: {} {} {error}",
            said["execution"], said["error"]
        )
        .into());
    }
    Ok(serde_json::from_slice(&fs::read(out)?)?)
}

/// Each place where two values differ.
pub fn differences(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let names: std::collections::BTreeSet<_> = x.keys().chain(y.keys()).collect();
            for name in names {
                differences(
                    &a[name.as_str()],
                    &b[name.as_str()],
                    &format!("{path}/{name}"),
                    out,
                );
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (at, (a, b)) in x.iter().zip(y).enumerate() {
                differences(a, b, &format!("{path}/{at}"), out);
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            // Name the nodes that only one list has, and go on with the others.
            let line = |node: &Value| match node["kind"].as_str() {
                Some("text") => node["value"].to_string(),
                _ => node["id"].to_string(),
            };
            out.push(format!(
                "{path}: jsdom has {} | trial has {}",
                x.len(),
                y.len()
            ));
            let mut rest = y.iter().enumerate().peekable();
            for (at, a) in x.iter().enumerate() {
                match rest.next_if(|(_, b)| a["kind"] == b["kind"]) {
                    Some((_, b)) => differences(a, b, &format!("{path}/{at}"), out),
                    None => out.push(format!("{path}/{at}: only jsdom has {}", line(a))),
                }
            }
            out.extend(rest.map(|(at, b)| format!("{path}/{at}: only the trial has {}", line(b))));
        }
        _ if a == b => {}
        _ => {
            let short = |value: &Value| value.to_string().chars().take(160).collect::<String>();
            out.push(format!("{path}: jsdom {} | trial {}", short(a), short(b)));
        }
    }
}

pub fn compare(
    dui: &Path,
    home: &Path,
    map: &Path,
    root: &Path,
    wasm: &Path,
    screen: &Screen,
) -> Result<Vec<String>> {
    let [jsdom, trial] = [None, Some(wasm)].map(|wasm| {
        // An expansion that dui keeps would answer for the other document.
        let copy = tempfile::tempdir()?;
        let copied = Command::new("cp")
            .arg("-r")
            .arg(home)
            .arg(copy.path().join("home"))
            .status()?;
        copied
            .success()
            .then_some(())
            .ok_or("cannot copy the project map")?;
        let home_copy = copy.path().join("home");
        let map = home_copy.join(map.strip_prefix(home)?);
        model(dui, &home_copy, &map, root, screen, wasm)
    });
    let mut out = Vec::new();
    differences(&jsdom?, &trial?, "", &mut out);
    Ok(out)
}
