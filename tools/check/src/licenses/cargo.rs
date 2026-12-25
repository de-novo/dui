use super::{CARGO, Review, path};
use crate::{Result, output};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    process::Command,
};

const TARGETS: &[&str] = &[
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
    "wasm32-unknown-unknown",
];

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
    resolve: Resolve,
}
#[derive(Deserialize)]
struct Package {
    id: String,
    name: String,
    version: String,
    license: Option<String>,
    source: Option<String>,
}
#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}
#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<Edge>,
}
#[derive(Deserialize)]
struct Edge {
    pkg: String,
    dep_kinds: Vec<Kind>,
}
#[derive(Deserialize)]
struct Kind {
    kind: Option<String>,
}

// A dependency may be build-only on one platform and linked on another.
// Traverse each graph independently before taking the union.
fn runtime(members: Vec<String>, nodes: &HashMap<String, Vec<Edge>>) -> HashSet<String> {
    let mut pending = members;
    let mut seen = HashSet::new();
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        if let Some(edges) = nodes.get(&id) {
            pending.extend(
                edges
                    .iter()
                    .filter(|e| e.dep_kinds.iter().any(|k| k.kind.is_none()))
                    .map(|e| e.pkg.clone()),
            );
        }
    }
    seen
}

pub(super) fn check(root: &str, review: &mut Review) -> Result {
    let mut packages = std::collections::BTreeMap::new();
    let mut linked = HashSet::new();
    for target in TARGETS {
        let raw = output(
            Command::new("cargo")
                .args([
                    "metadata",
                    "--locked",
                    "--format-version=1",
                    "--filter-platform",
                    target,
                    "--manifest-path",
                ])
                .arg(path(root, "Cargo.toml")),
        )?;
        let metadata: Metadata = serde_json::from_str(&raw)?;
        let nodes = metadata
            .resolve
            .nodes
            .into_iter()
            .map(|n| (n.id, n.deps))
            .collect::<HashMap<_, _>>();
        linked.extend(runtime(metadata.workspace_members, &nodes));
        for pkg in metadata.packages {
            if nodes.contains_key(&pkg.id) {
                packages.insert(pkg.id.clone(), pkg);
            }
        }
    }
    for (id, pkg) in packages {
        let Some(source) = pkg.source else { continue };
        let location = format!("{root}: {} {}", pkg.name, pkg.version);
        let exception = CARGO.iter().find(|e| e.name == pkg.name);
        if !review.license(&location, pkg.license.as_deref(), exception) {
            continue;
        }
        let spec = exception.ok_or("missing Cargo exception")?;
        if !matches!(
            source.as_str(),
            "registry+https://github.com/rust-lang/crates.io-index"
                | "sparse+https://index.crates.io/"
        ) {
            review.failures.push(format!(
                "{location} is an exception but not an unmodified crates.io copy"
            ));
        } else if spec.scope == "build" && linked.contains(&id) {
            review.failures.push(format!(
                "{location} is a build-only exception but is reachable at runtime"
            ));
        } else {
            review.used.insert(spec.name);
        }
    }
    Ok(())
}

#[test]
fn normal_edges_only() -> Result {
    let graph = serde_json::from_str(
        r#"{"a":[{"pkg":"b","dep_kinds":[{"kind":"build"}]},{"pkg":"c","dep_kinds":[{"kind":null}]}]}"#,
    )?;
    assert_eq!(
        runtime(vec!["a".into()], &graph),
        HashSet::from(["a".into(), "c".into()])
    );
    Ok(())
}
