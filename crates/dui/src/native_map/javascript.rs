//! Routes and navigation of React Native apps, read from syntax trees of the project's official
//! TypeScript compiler. No module of the app is loaded and nothing is written to it.
//!
//! `host` asks Node for trees, `tree` holds them and `kinds` names their parts. `files` finds the
//! sources, `modules` reads what each one declares and `resolve` follows names between them.
//! `expo` and `navigation` find the screens of the two routers, the latter with `factories`.
//! `expo_edges` and `navigation_edges`, with `navigation_hooks`, follow each screen through its
//! `component` bodies to the `values` that it navigates to. `report` orders the result.

mod component;
mod expo;
mod expo_edges;
mod factories;
mod files;
mod host;
mod kinds;
mod modules;
mod navigation;
mod navigation_edges;
mod navigation_hooks;
mod report;
mod resolve;
#[cfg(test)]
mod tests;
mod text;
mod tree;
mod values;

use super::{Error, Inventory};
use crate::{failure, replay::io};
use host::{Host, Stop};
use modules::Graph;
use report::Report;
use serde_json::Value;
use std::{collections::BTreeSet, path::Path, thread};

/// Walks over whole trees keep their own stacks. The rules that still recurse, such as those for
/// nested parentheses, get room for any source that the compiler itself can parse.
const STACK_BYTES: usize = 256 * 1024 * 1024;

pub(super) fn discover(app: &Path) -> Result<Inventory, Error> {
    let app = std::path::absolute(app).map_err(io)?;
    let root = files::resolve("/", &app.to_string_lossy());
    thread::Builder::new()
        .name("native-routes".to_owned())
        .stack_size(STACK_BYTES)
        .spawn(move || match inventory(&root) {
            Ok(inventory) => Ok(inventory),
            Err(Stop::Limitation(reason)) => {
                let reason = reason.lines().next().unwrap_or_default().to_owned();
                Ok(Inventory {
                    screens: Vec::new(),
                    edges: Vec::new(),
                    unresolved_edges: Vec::new(),
                    limitations: vec![reason],
                })
            }
            Err(Stop::Failed(error)) => Err(error),
        })
        .map_err(io)?
        .join()
        .map_err(|_| failure(3, "discover native JavaScript routes: the analysis stopped"))?
}

/// Whether the value counts as true in JavaScript.
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64() != Some(0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn uses_expo_router(manifest: &Value) -> Result<bool, Stop> {
    let dependency = ["peerDependencies", "dependencies", "devDependencies"]
        .iter()
        .find_map(|field| manifest[field].get("expo-router"));
    if dependency.is_some_and(is_truthy) {
        return Ok(true);
    }
    match &manifest["main"] {
        Value::Null => Ok(false),
        Value::String(main) => Ok(main.starts_with("expo-router/")),
        Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => Err(
            Stop::Limitation("manifest.main?.startsWith is not a function".to_owned()),
        ),
    }
}

fn inventory(root: &str) -> Result<Inventory, Stop> {
    let manifest = files::read(&files::resolve(root, "package.json")).map_err(Stop::Limitation)?;
    let manifest: Value =
        serde_json::from_str(&manifest).map_err(|error| Stop::Limitation(error.to_string()))?;
    let mut report = Report::default();
    let mut warnings = BTreeSet::new();
    if uses_expo_router(&manifest)? {
        let app = ["src/app", "app"]
            .map(|app| files::resolve(root, app))
            .into_iter()
            .find(|app| Path::new(app).is_dir());
        match app {
            Some(app) => warnings = expo_routes(root, &app, &mut report)?,
            None => {
                warnings.insert("No standard Expo Router app directory found".to_owned());
            }
        }
    } else {
        warnings = navigation_routes(root, &mut report)?;
    }
    Ok(report.inventory(warnings))
}

fn expo_routes(root: &str, app: &str, report: &mut Report) -> Result<BTreeSet<String>, Stop> {
    let routes = files::sources(app, true).map_err(Stop::Limitation)?;
    let files = files::reachable(root, &routes).map_err(Stop::Limitation)?;
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let graph = Graph::new(root, &files, Host::open(root, &files)?);
    expo::discover(root, app, &routes, &graph, report);
    let relations = expo_edges::relate(&report.entries, &graph);
    report.relate(relations);
    graph.finish()
}

fn navigation_routes(root: &str, report: &mut Report) -> Result<BTreeSet<String>, Stop> {
    let mut files = files::sources(root, false).map_err(Stop::Limitation)?;
    files.retain(|file| !text::has_infix(file, &["web"]));
    if files.is_empty() {
        return Ok(BTreeSet::new());
    }
    let graph = Graph::new(root, &files, Host::open(root, &files)?);
    navigation::discover(&files, &graph, report)?;
    let relations = navigation_edges::relate(&report.entries, &graph);
    report.relate(relations);
    graph.finish()
}
