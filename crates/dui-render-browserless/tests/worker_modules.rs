//! Inspect the actual bundler graph: type-only imports cannot impose order.
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path, process::Command};

const ENTRIES: [&str; 2] = ["worker.mjs", "server-worker.mts"];

fn modules(root: &Path, folder: &Path, all: &mut BTreeSet<String>) {
    for item in fs::read_dir(folder).expect("worker directory") {
        let path = item.expect("worker file").path();
        if path.is_dir() {
            if path != root.join("test-support") {
                modules(root, &path, all);
            }
            continue;
        }
        let name = path
            .strip_prefix(root)
            .expect("relative")
            .to_str()
            .expect("UTF-8")
            .replace('\\', "/");
        if let Some((base, "mts" | "mjs")) = name.rsplit_once('.')
            && !base.ends_with(".test")
            && !base.ends_with(".d")
        {
            all.insert(name);
        }
    }
}

fn visit(inputs: &Value, file: &str, stack: &mut Vec<String>, order: &mut Vec<String>) {
    assert!(
        !stack.iter().any(|s| s == file),
        "import cycle {stack:?} -> {file}"
    );
    if order.iter().any(|s| s == file) {
        return;
    }
    stack.push(file.to_owned());
    for dependency in inputs[file]["imports"].as_array().expect("module imports") {
        if dependency["external"] != true && dependency["kind"] == "import-statement" {
            visit(
                inputs,
                dependency["path"].as_str().expect("path"),
                stack,
                order,
            );
        }
    }
    stack.pop();
    order.push(file.to_owned());
}

#[test]
fn all_runtime_modules_are_reached_in_safe_order() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo");
    let root = repo.join("adapters/browserless-execute");
    let tmp = tempfile::tempdir().expect("bundle");
    let meta = tmp.path().join("inputs.json");
    let build = Command::new(repo.join("node_modules/esbuild/bin/esbuild"))
        .current_dir(&root)
        .args(ENTRIES)
        .args([
            "--bundle",
            "--platform=node",
            "--format=esm",
            "--packages=external",
        ])
        .arg(format!("--outdir={}", tmp.path().display()))
        .arg(format!("--metafile={}", meta.display()))
        .output()
        .expect("worker bundle");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let graph: Value = serde_json::from_slice(&fs::read(meta).expect("metafile")).expect("graph");
    let mut all = BTreeSet::new();
    modules(&root, &root, &mut all);
    let mut reached = BTreeSet::new();
    for entry in ENTRIES {
        let mut order = Vec::new();
        visit(&graph["inputs"], entry, &mut Vec::new(), &mut order);
        if entry == "worker.mjs" {
            let index = |name: &str| {
                order
                    .iter()
                    .position(|s| s == name)
                    .expect("required module")
            };
            assert!(index("host/memory.mts") < index("host/sandbox.mjs"));
        }
        reached.extend(order);
    }
    assert!(
        all.is_subset(&reached),
        "unreachable: {:?}",
        all.difference(&reached)
    );
    let waiting = all
        .iter()
        .filter(|name| {
            fs::read_to_string(root.join(name))
                .expect("worker source")
                .lines()
                .any(|line| {
                    line.starts_with("await ")
                        || ((line.starts_with("const ") || line.starts_with("let "))
                            && line
                                .split_once('=')
                                .is_some_and(|(_, tail)| tail.starts_with(" await ")))
                })
        })
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    assert_eq!(waiting, BTreeSet::from(ENTRIES));
}
