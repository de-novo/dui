//! Discover route declarations without starting an app or inventing capture cells.
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::model::{Screen, ScreenOrigin, capture::NativeSource};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

pub(crate) mod edges;
pub(crate) mod previews;
pub(crate) mod swift;
type Error = (u8, Value);

pub(crate) enum Adapter {
    Declared,
    JavaScript,
    Dart,
    Swift(swift::Project),
}

pub(crate) fn target(project: &Path) -> Result<Option<(PathBuf, Adapter)>, Error> {
    let profile = crate::surface::read_project_profile(project)?;
    if ["host", "path", "surface"]
        .iter()
        .any(|key| profile[key].is_string())
    {
        return Ok(None);
    }
    let app = project.join(profile["appRoot"].as_str().unwrap_or("."));
    let package_path = app.join("package.json");
    if package_path.is_file() {
        let package = crate::replay::read(&package_path)?;
        let is_native = crate::stacks::by_adapter("native-map-js").any(|stack| {
            let has_dep = ["dependencies", "devDependencies", "peerDependencies"]
                .iter()
                .any(|key| {
                    package[key].as_object().is_some_and(|deps| {
                        deps.keys().any(|name| {
                            stack.packages.iter().any(|pkg| pkg == name)
                                || stack.detection.as_ref().is_some_and(|detection| {
                                    detection
                                        .package_prefixes
                                        .iter()
                                        .any(|prefix| name.starts_with(prefix.as_str()))
                                })
                        })
                    })
                });
            let has_main = package["main"].as_str().is_some_and(|main| {
                stack.detection.as_ref().is_some_and(|detection| {
                    detection.main_entries.iter().any(|entry| entry == main)
                })
            });
            has_dep || has_main
        });
        if is_native {
            return Ok(Some((app, Adapter::JavaScript)));
        }
    }
    if app.join("pubspec.yaml").is_file() {
        return Ok(Some((app, Adapter::Dart)));
    }
    if let Some(project) = swift::detect(&app, &profile)? {
        return Ok(Some((app, Adapter::Swift(project))));
    }
    Ok(profile
        .get("sourcePreviews")
        .map(|_| (project.to_owned(), Adapter::Declared)))
}

#[derive(Deserialize)]
struct Route {
    path: String,
    #[serde(flatten)]
    declaration: NativeSource,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Inventory {
    screens: Vec<Route>,
    #[serde(default)]
    edges: Vec<edges::RawEdge>,
    #[serde(default)]
    unresolved_edges: Vec<edges::RawUnresolvedEdge>,
    #[serde(default)]
    limitations: Vec<String>,
}

fn output(command: &mut Command, operation: &str) -> Result<Output, Error> {
    let result = command
        .output()
        .map_err(|e| failure(3, &format!("{operation}: {e}")))?;
    if !result.status.success() {
        return Err(failure(
            3,
            &format!(
                "{operation}: {}",
                String::from_utf8_lossy(&result.stderr).trim()
            ),
        ));
    }
    Ok(result)
}

impl Adapter {
    pub(crate) fn discover(&self, app: &Path) -> Result<Inventory, Error> {
        let result = match self {
            Self::Declared => {
                return Ok(Inventory {
                    screens: vec![],
                    edges: vec![],
                    unresolved_edges: vec![],
                    limitations: vec![],
                });
            }
            Self::JavaScript => {
                let temp = tempfile::tempdir().map_err(io)?;
                let adapter_dir = temp.path().join("native-map");
                fs::create_dir_all(&adapter_dir).map_err(io)?;
                let script = adapter_dir.canonicalize().map_err(io)?.join("discover.mjs");
                fs::write(
                    &script,
                    include_bytes!("../../../adapters/native-map/discover-js.mjs"),
                )
                .and_then(|_| {
                    fs::write(
                        temp.path().join("typescript-compiler-discovery.mjs"),
                        include_bytes!("../../../adapters/typescript-compiler-discovery.mjs"),
                    )
                })
                .map_err(io)?;
                output(
                    Command::new("node").arg(script).arg(app),
                    "discover native JavaScript routes",
                )?
            }
            Self::Swift(project) => return project.discover(app),
            Self::Dart => {
                let tool = dart_tool()?;
                output(
                    Command::new("dart")
                        .arg(tool.join("bin/discover.dart"))
                        .arg(app)
                        .current_dir(&tool),
                    "discover Flutter routes",
                )?
            }
        };
        serde_json::from_slice(&result.stdout).map_err(io)
    }
}

/// Keep the locked analyzer in dui's cache so mapping an app never modifies its packages.
fn dart_tool() -> Result<PathBuf, Error> {
    let version = output(Command::new("dart").arg("--version"), "locate Dart SDK")?;
    let files = [
        (
            "pubspec.yaml",
            include_str!("../../../adapters/native-map/flutter/pubspec.yaml"),
        ),
        (
            "pubspec.lock",
            include_str!("../../../adapters/native-map/flutter/pubspec.lock"),
        ),
        (
            "bin/discover.dart",
            include_str!("../../../adapters/native-map/flutter/bin/discover.dart"),
        ),
    ];
    let mut digest = Sha256::new();
    digest.update(&version.stdout);
    digest.update(&version.stderr);
    for (_, contents) in files {
        digest.update(contents.as_bytes());
    }
    let tool = archive::home_dir()?
        .join("tools")
        .join("flutter-map")
        .join(format!("{:x}", digest.finalize()));
    fs::create_dir_all(tool.join("bin")).map_err(io)?;
    let lock = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(tool.join("prepare.lock"))
        .map_err(io)?;
    lock.lock().map_err(io)?;
    for (name, contents) in files {
        let file = tool.join(name);
        if !file.is_file() {
            fs::write(file, contents).map_err(io)?;
        }
    }
    // Pub validates both the lockfile and the active package cache. The offline
    // path also works after the first install on a disconnected machine.
    let offline = Command::new("dart")
        .args(["pub", "get", "--offline", "--enforce-lockfile"])
        .current_dir(&tool)
        .output()
        .map_err(io)?;
    if !offline.status.success() {
        output(
            Command::new("dart")
                .args(["pub", "get", "--enforce-lockfile"])
                .current_dir(&tool),
            "prepare locked Dart analyzer",
        )?;
    }
    Ok(tool)
}

impl Inventory {
    pub(crate) fn archive(&self, out: &Path, project: &Path) -> Reply {
        fs::create_dir_all(out).map_err(io)?;
        let mut nodes = Vec::new();
        let mut sources = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut screen_ids = BTreeMap::new();
        for route in &self.screens {
            let source = &route.declaration;
            let screen = Screen::new(
                &route.path,
                ScreenOrigin::Native {
                    declaration: source.clone(),
                },
            )
            .map_err(io)?;
            let key: edges::ScreenKey = (
                route.path.clone(),
                source.name.clone(),
                source.source.clone(),
                source.line.map(std::num::NonZeroU32::get),
            );
            screen_ids.entry(key).or_insert_with(|| screen.id().clone());
            if !ids.insert(screen.id().clone()) {
                continue;
            }
            sources.insert(source.source.clone());
            nodes.push(json!({"id":screen.id(), "kind":"screen", "label":screen.path(), "nativeSource":source}));
        }
        for node in previews::nodes(project)? {
            sources.insert(
                node["nativeSource"]["source"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            );
            nodes.push(node);
        }
        let relations = edges::compile(&screen_ids, &self.edges, &self.unresolved_edges);
        sources.extend(relations.evidence_sources);
        let discovery = json!({
            "kind": "native-source",
            "declared": nodes.len(),
            "resolvedRelations": relations.edges.len(),
            "unresolvedRelations": relations.unresolved,
            "limitations": self.limitations,
        });
        let graph = json!({
            "nodes": nodes,
            "overview": [],
            "cells": [],
            "edges": relations.edges,
            "screenDiscovery": discovery,
        });
        let report = json!({
            "screenDiscovery": discovery,
            "sourceFiles": sources,
            "cells": [],
            "coverage": crate::coverage::base(&[]),
        });
        analysis::store(&out.join("graph.json"), &graph)?;
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU32;

    #[test]
    fn archive_emits_evidence_backed_edges_and_unresolved_reasons() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("app");
        let out = dir.path().join("out");
        fs::create_dir_all(&project).expect("project dir");
        let home_decl = NativeSource {
            name: "Home".into(),
            source: "src/Stack.tsx".into(),
            line: NonZeroU32::new(5),
            project_scope: None,
            condition: None,
            dynamic: false,
        };
        let detail_decl = NativeSource {
            name: "Detail".into(),
            source: "src/Stack.tsx".into(),
            line: NonZeroU32::new(6),
            project_scope: None,
            condition: None,
            dynamic: false,
        };
        let home_ref = edges::ScreenRef {
            path: "/".into(),
            name: "Home".into(),
            source: "src/Stack.tsx".into(),
            line: NonZeroU32::new(5),
        };
        let detail_ref = edges::ScreenRef {
            path: "/detail".into(),
            name: "Detail".into(),
            source: "src/Stack.tsx".into(),
            line: NonZeroU32::new(6),
        };
        let inventory = Inventory {
            screens: vec![
                Route {
                    path: "/".into(),
                    declaration: home_decl,
                },
                Route {
                    path: "/detail".into(),
                    declaration: detail_decl,
                },
            ],
            edges: vec![edges::RawEdge {
                from: home_ref.clone(),
                to: detail_ref.clone(),
                navigation_kind: edges::NavigationKind::Navigate,
                source: "src/Home.tsx".into(),
                line: NonZeroU32::new(12).expect("line"),
                call: "navigation.navigate(\"Detail\")".into(),
                target: "Detail".into(),
                condition: None,
                via: vec![],
            }],
            unresolved_edges: vec![edges::RawUnresolvedEdge {
                from: Some(home_ref),
                navigation_kind: edges::NavigationKind::Navigate,
                source: "src/Home.tsx".into(),
                line: NonZeroU32::new(18).expect("line"),
                call: "navigation.navigate(nextRoute)".into(),
                reason: "dynamic-target".into(),
                detail: "Navigation target `nextRoute` cannot be statically resolved.".into(),
                target: None,
                candidates: vec![],
                condition: None,
                via: vec![],
            }],
            limitations: vec![],
        };

        let report = inventory.archive(&out, &project).expect("archive");
        let graph = crate::replay::read(&out.join("graph.json")).expect("graph");
        assert_eq!(report["screenDiscovery"], graph["screenDiscovery"]);
        assert_eq!(report["screenDiscovery"]["declared"], 2);
        assert_eq!(report["screenDiscovery"]["resolvedRelations"], 1);
        assert_eq!(
            report["screenDiscovery"]["unresolvedRelations"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );
        assert_eq!(graph["edges"].as_array().map(Vec::len), Some(1));
        assert_eq!(graph["edges"][0]["kind"], "linksTo");
        assert_eq!(graph["edges"][0]["provenance"], "extracted");
        assert_eq!(graph["edges"][0]["evidence"][0]["source"], "src/Home.tsx");
        assert_eq!(graph["edges"][0]["evidence"][0]["line"], 12);
        assert!(
            report["sourceFiles"]
                .as_array()
                .is_some_and(|files| files.iter().any(|f| f == "src/Home.tsx"))
        );
    }
}
