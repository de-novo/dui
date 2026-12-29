//! Runs `dui expand` twice, with the shipped document worker and with the trial, and compares the
//! models. This program takes the place of `node` for `dui expand`, so nothing in dui changes.
use crate::{Result, entry};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

const STAND_IN: &str = "DUI_RUST_DOM_STAND_IN";

/// One screen of a built page, and how to reach it.
pub struct Screen {
    pub component: &'static str,
    /// Where the page starts. dui picks the address of a screen without a click.
    pub start: &'static str,
    /// The element whose click leads to the screen.
    pub click: Option<&'static str>,
    /// The session storage at the start.
    pub session: &'static [(&'static str, &'static str)],
}
/// What `dui expand` needs beside the screen.
pub struct Project<'a> {
    pub dui: &'a Path,
    /// It has the project map and no earlier expansion.
    pub home: &'a Path,
    pub map: &'a Path,
    /// The folder of the built page. Its parent is the project.
    pub root: &'a Path,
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
    for (node, _) in &all {
        let attributes = &node["attributes"];
        let first = shell(node);
        let mut sheet = match (node["tag"].as_str(), attributes["rel"].as_str()) {
            (Some("link"), Some("stylesheet")) => {
                let href = attributes["href"].as_str().unwrap_or_default();
                let file = format!("{root}{href}");
                if href.starts_with('/') {
                    json!({
                        "kind": "link", "href": href, "status": "readable",
                        "resolvedHref": format!("https://dui.local{href}"),
                        "source": "local-file", "contentType": "text/css; charset=utf-8",
                        "cssText": fs::read_to_string(&file)?, "file": file,
                    })
                } else {
                    let why = "offline: the remote resource cache has no copy";
                    json!({
                        "kind": "link", "href": href, "resolvedHref": href,
                        "status": "unreadable", "source": "remote-resource",
                        "reason": format!("remote stylesheet {href} was not read: {why}"),
                    })
                }
            }
            (Some("style"), _) => {
                let texts = node["children"].as_array().into_iter().flatten();
                let texts = texts.filter_map(|text| text["value"].as_str());
                json!({
                    "kind": "style", "status": "readable", "source": "element-text",
                    "cssText": texts.collect::<String>(),
                })
            }
            _ => continue,
        };
        if first {
            sheet["initialHref"] = sheet["href"].clone();
            sheet["initialBaseURI"] = "https://dui.local/".into();
        }
        sheet["order"] = sheets.len().into();
        sheet["ownerXpath"] = node["xpath"].clone();
        sheet["media"] = "".into();
        sheet["disabled"] = false.into();
        sheet["runtimeModified"] = false.into();
        sheet["initial"] = first.into();
        sheets.push(sheet);
    }
    let initial = sheets
        .iter()
        .filter(|sheet| sheet["initial"] == true)
        .count();
    for sheet in sheets.iter_mut().filter(|sheet| sheet["initial"] == true) {
        sheet["initialOwnerCount"] = initial.into();
    }
    let modules: Vec<_> = report["modules"].as_array().into_iter().flatten().collect();
    let modules: Vec<_> = modules
        .into_iter()
        .map(|name| format!("{root}{}", name.as_str().unwrap_or_default()))
        .collect();
    let scripts = count(&|node| node["tag"] == "script");
    // The elements whose size the page asked for without an answer.
    let (mut unknown, mut lookups) = (Vec::new(), Vec::new());
    for (node, _) in &all {
        let path = &node["xpath"];
        for api in node["measurement"]["reads"]
            .as_array()
            .into_iter()
            .flatten()
        {
            unknown.push(json!({"api": api, "xpath": path, "status": "unknown"}));
            lookups.push(json!({"xpath": path, "settledXpath": path}));
        }
    }
    let sized = |read: &&Value| read["api"] == "getBoundingClientRect";
    let answers = unknown.iter().filter(sized).count();
    let waiting = unknown.len() - answers;
    let first = unknown.iter().position(|read| sized(&read));
    let answers = first.map(|at| {
        json!({
            "count": answers, "apis": {"getBoundingClientRect": answers},
            "first": {"api": unknown[at]["api"], "xpath": unknown[at]["xpath"], "readIndex": at + 1},
        })
    });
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
    for file in sheets.iter().filter_map(|sheet| sheet["file"].as_str()) {
        reads.push(read("asset", file)?);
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
            "finalBodyElementCount": count(&body), "moduleScriptCount": scripts,
            "addedBodyElementCount": added.len(), "clientMounted": !added.is_empty(),
            "addedElements": added,
        },
        "measurementReads": {
            "round": 0, "count": unknown.len(), "truncated": 0, "reads": unknown,
            "viewportScrollReads":
                {"width": 0, "height": 0, "unknownWidth": 0, "unknownHeight": 0},
            "lookupCount": lookups.len(), "lookups": lookups,
            "pendingResizes": waiting, "nonFiniteAnswers": answers,
        },
        "stylesheets": sheets, "tree": tree,
    }))
}

/// Keeps the first run of the shipped worker for this screen, so that it can be repeated alone.
fn keep(arguments: &[String], folder: &Path) -> Result {
    if fs::create_dir(folder).is_err() {
        return Ok(());
    }
    let at = arguments.iter().position(|argument| argument == "--html");
    let worker = at.and_then(|at| arguments.get(at - 1)).ok_or("no worker")?;
    let from = Path::new(worker).parent().ok_or("no folder")?;
    let mut copied = Command::new("cp");
    let copied = copied.arg("-r").arg(from.join(".")).arg(folder);
    copied
        .status()?
        .success()
        .then_some(())
        .ok_or("cannot copy the worker")?;
    // The owner is the `dui` that started this run.
    let mut kept = Vec::new();
    let mut all = arguments.iter();
    while let Some(argument) = all.next() {
        match argument.as_str() {
            "--caller" => drop(all.next()),
            "--owned-by-dui" => {}
            _ => kept
                .push(argument.replace(&from.display().to_string(), &folder.display().to_string())),
        }
    }
    fs::write(folder.join("arguments.json"), serde_json::to_vec(&kept)?)?;
    Ok(())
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
            let session = &state["environment"]["sessionStorage"];
            let session = session.as_object().cloned().unwrap_or_default();
            let session = Value::Object(session).to_string();
            let url = match click {
                Some(_) => text("start"),
                None => after(&arguments, "--base-url").ok_or("no address")?,
            };
            let mut node = Command::new(text("node"));
            entry(
                &mut node,
                None,
                Path::new(text("wasm")),
                Path::new(root),
                url,
            );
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
            arguments[at.ok_or("no address")? + 1] = text("start").into();
        }
        if run.is_some() {
            keep(&arguments, Path::new(text("keep")))?;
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

/// The model of one screen, on the trial if there is a `wasm`. Otherwise on the shipped worker, whose
/// run goes into `keep`.
fn model(project: &Project, screen: &Screen, wasm: Option<&Path>, keep: &Path) -> Result<Value> {
    let Project {
        dui,
        home,
        map,
        root,
    } = project;
    let work = tempfile::tempdir()?;
    let node = String::from_utf8(Command::new("which").arg("node").output()?.stdout)?;
    let plan = json!({
        "node": node.trim(), "click": screen.click, "trial": wasm.is_some(), "wasm": wasm,
        "start": screen.start, "keep": keep,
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
    let session = screen.session.iter();
    let session = session
        .map(|(key, value)| ((*key).to_owned(), Value::from(*value)))
        .collect();
    let said = screen
        .session
        .iter()
        .map(|(key, _)| ((*key).to_owned(), "trial".into()))
        .collect();
    let (session, said) = (Value::Object(session), Value::Object(said));
    let state = json!({
        "execution": {"artifactRoot": root, "sessionStorage": session},
        "provenance": {"execution": {"sessionStorage": said}},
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
            let line = |node: &Value| match (node["kind"].as_str(), &node["id"]) {
                (Some("text"), _) => node["value"].to_string(),
                (_, Value::Null) => node.to_string().chars().take(160).collect(),
                (_, id) => id.to_string(),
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

/// The places where the models of the shipped worker and of the trial differ.
pub fn compare(
    project: &Project,
    screen: &Screen,
    wasm: &Path,
    keep: &Path,
) -> Result<Vec<String>> {
    let [jsdom, trial] = [None, Some(wasm)].map(|wasm| {
        // An expansion that dui keeps would answer for the other document.
        let copy = tempfile::tempdir()?;
        let home = copy.path().join("home");
        let mut copied = Command::new("cp");
        let copied = copied.arg("-r").arg(project.home).arg(&home).status()?;
        copied
            .success()
            .then_some(())
            .ok_or("cannot copy the project map")?;
        let map = home.join(project.map.strip_prefix(project.home)?);
        let project = Project {
            home: &home,
            map: &map,
            ..*project
        };
        model(&project, screen, wasm, keep)
    });
    let mut out = Vec::new();
    differences(&jsdom?, &trial?, "", &mut out);
    Ok(out)
}
