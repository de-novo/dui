use crate::{Dependency, Package, Result, inheritance, packages, rust_sources};
use std::fs;

// Architecture §6.1. An unlisted workspace crate must make its role explicit.
fn allowed(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "dui-core" | "dui-chromium" | "dui-loopback" | "dui-remote-cache" | "dui-check" => {
            Some(&[])
        }
        "dui-css" | "dui-ports" | "dui-layout" | "dui-native-map" => Some(&["dui-core"]),
        "dui-live-check" => Some(&["dui-chromium", "dui-core"]),
        "dui-app" | "dui-storage" => Some(&["dui-core", "dui-ports"]),
        "dui-dom" | "dui-expand" => Some(&["dui-core", "dui-css"]),
        "dui-built-css" => Some(&["dui-core", "dui-css", "dui-remote-cache"]),
        "dui-layout-reads" => Some(&["dui-core", "dui-css", "dui-layout"]),
        s if s.starts_with("dui-lang-") => {
            Some(&["dui-core", "dui-ports", "dui-css", "dui-built-css"])
        }
        s if s.starts_with("dui-host-") || s.starts_with("dui-render-") => {
            Some(&["dui-core", "dui-ports"])
        }
        _ => None,
    }
}

const PURE: &[(&str, &[&str])] = &[
    (
        "dui-core",
        &["csv", "serde", "serde_json", "sha2", "unicode-segmentation"],
    ),
    (
        "dui-css",
        &["dui-core", "sha2", "tree-sitter", "tree-sitter-css"],
    ),
    (
        "dui-layout",
        &[
            "dui-core",
            "serde",
            "serde_json",
            "taffy",
            "unicode-bidi",
            "unicode-linebreak",
            "unicode-properties",
            "unicode-segmentation",
        ],
    ),
    (
        "dui-layout-reads",
        &["dui-core", "dui-css", "dui-layout", "serde_json"],
    ),
    ("dui-dom", &["dui-core", "dui-css"]),
    ("dui-native-map", &["dui-core", "serde", "serde_json"]),
];

fn production(pkg: &Package) -> impl Iterator<Item = &str> {
    pkg.dependencies
        .iter()
        .filter(|d| d.kind.as_deref() != Some("dev"))
        .map(|d| d.name.as_str())
}

fn edges(workspace: &[Package]) -> Result {
    for pkg in workspace {
        let name = &pkg.name;
        if name == "dui" {
            continue;
        }
        let deps = allowed(name).ok_or_else(|| {
            format!("unexpected workspace crate '{name}' missing from dependency policy")
        })?;
        for dep in production(pkg) {
            if workspace.iter().any(|p| p.name == dep) && !deps.contains(&dep) {
                let list = if deps.is_empty() {
                    "none".to_string()
                } else {
                    deps.join(", ")
                };
                return Err(format!("architecture violation: crate '{name}' may not depend on workspace crate '{dep}' (allowed: {list})").into());
            }
        }
        // The sheet reader of dui-css is C code, which the WebAssembly of the document cannot have.
        let reads_sheets = |dep: &Dependency| {
            dep.name == "dui-css"
                && (dep.uses_default_features || dep.features.iter().any(|name| name == "sheets"))
        };
        if name == "dui-dom" && pkg.dependencies.iter().any(reads_sheets) {
            return Err("architecture violation: crate 'dui-dom' may use 'dui-css' only without its feature 'sheets'".into());
        }
    }
    Ok(())
}

pub fn check() -> Result {
    let workspace = packages("Cargo.toml")?;
    inheritance::check(&workspace)?;
    edges(&workspace)?;
    for &(name, allowed) in PURE {
        let pkg = workspace
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| format!("missing purity-policy crate '{name}'"))?;
        for dep in production(pkg) {
            if !allowed.contains(&dep) {
                return Err(format!("purity violation: crate '{name}' may not directly depend on '{dep}' (allowed: {})",allowed.join(", ")).into());
            }
        }
    }
    // These libraries must take all inputs as arguments, including in unit-test sources.
    for name in [
        "dui-core",
        "dui-css",
        "dui-dom",
        "dui-layout",
        "dui-native-map",
        "dui-layout-reads",
    ] {
        for path in rust_sources(format!("crates/{name}/src").as_ref())? {
            let source = fs::read_to_string(&path)?;
            for effect in [
                "std::fs",
                "std::env",
                "std::net",
                "std::process",
                "std::io",
                "SystemTime",
                "Instant::now",
                "thread_rng",
                "rand::",
            ] {
                if source.contains(effect) {
                    return Err(format!(
                        "purity violation: {} uses forbidden effect {effect}",
                        path.display()
                    )
                    .into());
                }
            }
        }
    }
    let mut crates: Vec<_> = workspace.iter().map(|p| &p.name).collect();
    crates.sort();
    #[derive(serde::Serialize)]
    struct Report<'a> {
        status: &'static str,
        crates: Vec<&'a String>,
    }
    println!(
        "{}",
        serde_json::to_string(&Report {
            status: "ok",
            crates
        })?
    );
    Ok(())
}

#[test]
fn only_dev_edges_are_exempt() -> Result {
    let mut workspace: Vec<Package> = serde_json::from_str(
        r#"[
        {"name":"dui-core","version":"1","dependencies":[{"name":"dui-ports","kind":"dev"}]},
        {"name":"dui-ports","version":"1","dependencies":[]}
    ]"#,
    )?;
    edges(&workspace)?;
    for kind in [None, Some("build".into())] {
        workspace[0].dependencies[0].kind = kind;
        assert_eq!(
            edges(&workspace).expect_err("forbidden edge").to_string(),
            "architecture violation: crate 'dui-core' may not depend on workspace crate 'dui-ports' (allowed: none)"
        );
    }
    Ok(())
}

#[test]
fn the_document_uses_the_css_rules_without_the_sheet_reader() -> Result {
    let mut workspace: Vec<Package> = serde_json::from_str(
        r#"[
        {"name":"dui-dom","version":"1","dependencies":[{"name":"dui-css","kind":null}]},
        {"name":"dui-css","version":"1","dependencies":[]}
    ]"#,
    )?;
    edges(&workspace)?;
    workspace[0].dependencies[0].features = vec!["sheets".into()];
    assert!(edges(&workspace).is_err());
    workspace[0].dependencies[0].features.clear();
    workspace[0].dependencies[0].uses_default_features = true;
    assert!(edges(&workspace).is_err());
    Ok(())
}
