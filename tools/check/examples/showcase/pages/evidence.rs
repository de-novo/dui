//! Require an executed result for every published screen and state.
use super::{rows, text};
use crate::{Result, files};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
pub(crate) struct Counts {
    pub(crate) executed: usize,
    pub(crate) unverified: usize,
}

const FALLBACK: &str = ": execution unavailable or failed, static fallback";

/// The digest in the name of an executed document file.
fn document_digest(file: &str) -> Option<&str> {
    file.strip_prefix("browserless-dom-")?
        .strip_suffix(".json")
        .filter(|digest| files::is_digest(digest))
}

/// The screens that report an outcome, and whether each one stays unverified.
fn outcomes<'a>(
    source: &BTreeMap<&str, &Value>,
    model: &'a Value,
    label: &str,
) -> Result<BTreeMap<&'a str, bool>> {
    let mut outcomes = BTreeMap::new();
    for diagnostic in rows(&model["diagnostics"]) {
        let (code, message) = (text(diagnostic, "code"), text(diagnostic, "message"));
        ensure!(
            code != "execution-failed",
            "{label} static fallback {message}"
        );
        let (id, unverified) = if let Some(id) = message.strip_suffix(": executed, unverified") {
            (id, true)
        } else if let Some(id) = message.strip_suffix(": executed") {
            (id, false)
        } else {
            ensure!(
                code != "browserless-execution",
                "{label} malformed execution status"
            );
            ensure!(
                !message.ends_with(FALLBACK),
                "{label} invalid outcome {message}"
            );
            continue;
        };
        let screen = source
            .get(id)
            .filter(|_| !outcomes.contains_key(id))
            .ok_or_else(|| format!("{label} unexpected or duplicate outcome {id}"))?;
        ensure!(
            diagnostic["location"] == screen["location"],
            "{label} misassigned outcome {id}"
        );
        ensure!(
            if unverified {
                !code.trim().is_empty() && code != "browserless-execution"
            } else {
                code == "browserless-execution"
            },
            "{label} invalid outcome {id}"
        );
        outcomes.insert(id, unverified);
    }
    Ok(outcomes)
}

/// The executed document that a screen's root comes from.
fn root_file<'a>(root: &'a Value, original: &Value, label: &str) -> Result<&'a str> {
    let id = text(original, "id");
    let file = text(&root["location"], "file");
    if file.starts_with("browserless-dom-") {
        return Ok(file);
    }
    // Fragment expansion wraps the settled siblings in a source-owned container. A single
    // unrelated DOM node in a static tree cannot establish execution.
    let children = rows(&root["children"]);
    ensure!(
        root["tag"] == "div"
            && root["role"] == "container"
            && !file.is_empty()
            && children.len() >= 2,
        "{label} missing source wrapper {id}"
    );
    ensure!(
        root["location"] == original["location"],
        "{label} misassigned wrapper {id}"
    );
    let file = text(&children[0]["location"], "file");
    ensure!(
        children
            .iter()
            .all(|child| child["kind"] == "element" && child["location"]["file"] == file),
        "{label} mixed wrapper evidence {id}"
    );
    Ok(file)
}

/// Validates the public model boundary without changing the CLI's fallback behavior.
pub(crate) fn require_executed(source: &[Value], model: &Value, label: &str) -> Result<Counts> {
    let mut expected: BTreeMap<_, _> = source.iter().map(|s| (text(s, "id"), s)).collect();
    ensure!(
        !source.is_empty() && source.len() == expected.len(),
        "{label} invalid source IDs"
    );
    let components = model["components"].as_array().ok_or("Missing components")?;
    let roots: BTreeMap<_, _> = components
        .iter()
        .map(|c| (text(c, "id"), &c["root"]))
        .collect();
    ensure!(
        roots.len() == components.len(),
        "{label} duplicate component"
    );
    let outcomes = outcomes(&expected, model, label)?;
    let list = model["files"].as_array().ok_or("Missing files")?;
    let registered: BTreeMap<_, _> = list
        .iter()
        .map(|f| (text(f, "path"), text(f, "sha256")))
        .collect();
    ensure!(registered.len() == list.len(), "{label} duplicate file");
    for screen in model["screens"].as_array().ok_or("Missing screens")? {
        let id = text(screen, "id");
        let original = expected
            .remove(id)
            .ok_or_else(|| format!("{label} unexpected or duplicate screen {id}"))?;
        for key in ["component", "route", "routeTemplate", "location"] {
            ensure!(
                screen[key] == original[key],
                "{label} misassigned screen {id}"
            );
        }
        ensure!(outcomes.contains_key(id), "{label} missing execution {id}");
        let root = roots
            .get(text(screen, "component"))
            .filter(|root| root["kind"] == "element")
            .ok_or_else(|| format!("{label} missing rendered element {id}"))?;
        let file = root_file(root, original, label)?;
        let digest = document_digest(file);
        ensure!(
            digest.is_some() && registered.get(file).copied() == digest,
            "{label} missing browserless root {id}"
        );
    }
    ensure!(
        expected.is_empty(),
        "{label} dropped IDs {:?}",
        expected.keys()
    );
    Ok(Counts {
        executed: outcomes.len(),
        unverified: outcomes.values().filter(|unverified| **unverified).count(),
    })
}

/// Only names and slot assignments already declared in the public archive may select a variant.
/// Execution inputs stay in the private run directory.
pub(crate) fn state_screens(
    screens: &[Value],
    published: &Value,
    inputs: &Value,
) -> Result<Vec<(String, Value)>> {
    ensure!(
        inputs["defaultState"] == published["defaultState"],
        "Default state mismatch"
    );
    let mut variants = Vec::new();
    for (state, values) in published["states"].as_object().ok_or("Missing states")? {
        if published["defaultState"] == **state {
            continue;
        }
        let private = inputs["states"]
            .get(state)
            .ok_or("Missing private execution state")?;
        ensure!(private["slots"] == values["slots"], "State slot mismatch");
        let slots = values["slots"].as_object();
        let mut owners = screens.iter().filter(|screen| {
            let prefix = format!("{}.", text(screen, "component"));
            slots.is_some_and(|slots| {
                !slots.is_empty() && slots.keys().all(|slot| slot.starts_with(&prefix))
            })
        });
        let (Some(owner), None) = (owners.next(), owners.next()) else {
            return Err("Missing or ambiguous state owner".into());
        };
        variants.push((state.clone(), owner.clone()));
    }
    Ok(variants)
}

pub(crate) fn check_state_screen(screen: &Value, model: &Value) -> Result {
    let [actual] = rows(&model["screens"]) else {
        return Err("A state model has one screen".into());
    };
    for key in ["id", "component", "route"] {
        ensure!(actual[key] == screen[key], "Different state screen");
    }
    let id = text(screen, "id");
    let proofs = [format!("{id}: executed"), format!("{id}: executed, unverified")];
    let diagnostics = rows(&model["diagnostics"]);
    ensure!(
        diagnostics
            .iter()
            .filter(|d| proofs.iter().any(|proof| d["message"] == **proof))
            .count()
            == 1
            && !diagnostics.iter().any(|d| d["code"] == "execution-failed"),
        "Missing state execution"
    );
    Ok(())
}

pub(crate) fn check_state_bytes(screen: &Value, bytes: &[u8], sha256: &str) -> Result {
    ensure!(files::hex(bytes) == sha256, "State payload digest mismatch");
    require_executed(
        std::slice::from_ref(screen),
        &serde_json::from_slice(bytes)?,
        text(screen, "id"),
    )?;
    Ok(())
}

/// The file of one state of one screen at one width.
pub(crate) fn state_file(width: u64, state: &str, screen: &str) -> String {
    format!(
        "state-{width}-{}.json",
        files::hex(json!([state, screen]).to_string())
    )
}
