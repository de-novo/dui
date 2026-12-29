//! Whole apps through the shipped path: files on disk, the installed compiler and the inventory.
use super::{super::edges::RawUnresolvedEdge, *};
use std::{collections::BTreeMap, fs};

mod expo;
mod navigation;

fn repository() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn write(root: &Path, files: &[(&str, &str)], dependencies: &[&str]) {
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, text).expect("source");
    }
    let dependencies: BTreeMap<&str, &str> = dependencies.iter().map(|name| (*name, "*")).collect();
    let manifest = serde_json::json!({ "dependencies": dependencies });
    fs::write(root.join("package.json"), manifest.to_string()).expect("manifest");
}

/// Resolve from this fixture; the adapter itself must always use the project's compiler.
fn fixture(files: &[(&str, &str)], dependencies: &[&str]) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("fixture");
    write(root.path(), files, dependencies);
    let compiler = repository()
        .join("node_modules/typescript")
        .canonicalize()
        .expect("run npm ci for the official TypeScript compiler");
    fs::create_dir(root.path().join("node_modules")).expect("node_modules");
    std::os::unix::fs::symlink(compiler, root.path().join("node_modules/typescript"))
        .expect("compiler link");
    root
}

fn inventory_of(files: &[(&str, &str)], dependencies: &[&str]) -> Inventory {
    let root = fixture(files, dependencies);
    discover(root.path()).expect("inventory")
}

fn has_limitation(result: &Inventory, text: &str) -> bool {
    result
        .limitations
        .iter()
        .any(|reason| reason.contains(text))
}

fn unresolved<'a>(result: &'a Inventory, reason: &str) -> &'a RawUnresolvedEdge {
    result
        .unresolved_edges
        .iter()
        .find(|edge| edge.reason == reason)
        .unwrap_or_else(|| panic!("no {reason}: {:?}", result.unresolved_edges))
}

#[test]
fn a_missing_compiler_is_the_only_limitation() {
    let root = tempfile::tempdir().expect("fixture");
    write(
        root.path(),
        &[(
            "app/index.tsx",
            "export default function Home() { return null }",
        )],
        &["expo-router"],
    );
    let result = discover(root.path()).expect("inventory");
    assert!(result.screens.is_empty());
    let [reason] = result.limitations.as_slice() else {
        panic!("{:?}", result.limitations);
    };
    assert!(
        reason.starts_with("project requires official stable TypeScript 7.x, or a direct"),
        "{reason}"
    );
}

#[test]
fn deep_trees_and_groups_that_contain_themselves_do_not_exhaust_the_stack() {
    let sum = "+ 'x'".repeat(20_000);
    let and = "&& a".repeat(2_000);
    let home = format!(
        "import {{ Link }} from 'expo-router'\nconst deep = 'x' {sum}\n\
         export default function Home({{ a }}) {{ return a {and} && <Link href=\"/\" /> }}\n"
    );
    let result = inventory_of(&[("app/index.tsx", &home)], &["expo-router"]);
    assert_eq!(result.edges.len(), 1, "{:?}", result.limitations);

    let looped = "import { createStackNavigator } from '@react-navigation/stack'\n\
         const loop = { groups: { again: loop } }\nconst Stack = createStackNavigator(loop)\n";
    let result = inventory_of(&[("Routes.tsx", looped)], &["@react-navigation/stack"]);
    assert_eq!(result.limitations, ["Maximum call stack size exceeded"]);
}
