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
pub(super) fn fixture(files: &[(&str, &str)], dependencies: &[&str]) -> tempfile::TempDir {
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

/// ECMAScript strings may hold a lone surrogate, but the model holds only Unicode text.
#[test]
fn a_lone_surrogate_in_a_target_becomes_the_replacement_character() {
    let home = "import { router } from 'expo-router'\n\
         export default function Home() { router.push('/\\ud83d'); return null }\n";
    let result = inventory_of(&[("app/index.tsx", home)], &["expo-router"]);
    assert_eq!(result.screens.len(), 1);
    let edge = unresolved(&result, "unknown-target");
    assert_eq!(edge.target.as_deref(), Some("/\u{fffd}"));
}

/// The compiler cannot give the text of every literal in such a file. The old script never asked.
#[test]
fn a_file_with_millions_of_literals_does_not_hide_the_screens() {
    let routes = "import { createStackNavigator } from '@react-navigation/stack'\n\
         const Stack = createStackNavigator()\n\
         export const all = <Stack.Navigator><Stack.Screen name=\"Home\"/></Stack.Navigator>\n";
    let data = format!(
        "import '@react-navigation/stack'\nexport const data = [{}]\n",
        "0,".repeat(2_200_000)
    );
    let result = inventory_of(
        &[("Routes.tsx", routes), ("data.js", &data)],
        &["@react-navigation/stack"],
    );
    assert_eq!(result.screens.len(), 1, "{:?}", result.limitations);
    assert!(result.limitations.is_empty(), "{:?}", result.limitations);
}

/// JSX allows `<x:Navigator>`. It owns no screens and must not hide the others.
#[test]
fn a_namespaced_tag_does_not_stop_discovery() {
    let routes = "import { createStackNavigator } from '@react-navigation/stack'\n\
         const Stack = createStackNavigator()\n\
         export const other = <x:Navigator><Stack.Screen name=\"Stray\"/></x:Navigator>\n\
         export const all = <Stack.Navigator><Stack.Screen name=\"Home\"/></Stack.Navigator>\n";
    let result = inventory_of(&[("Routes.tsx", routes)], &["@react-navigation/stack"]);
    let names: Vec<_> = result.screens.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(names, ["Home"], "{:?}", result.limitations);
}

/// Node ends a line of input at U+2028 and U+2029, and file names may hold them.
#[test]
fn a_line_separator_in_a_path_reaches_the_compiler() {
    let routes = "import { createStackNavigator } from '@react-navigation/stack'\n\
         const Stack = createStackNavigator()\n\
         export const all = <Stack.Navigator><Stack.Screen name=\"Home\"/></Stack.Navigator>\n";
    let result = inventory_of(
        &[("p\u{2028}q\u{2029}r.tsx", routes)],
        &["@react-navigation/stack"],
    );
    assert_eq!(result.screens.len(), 1, "{:?}", result.limitations);
}

#[test]
fn an_app_without_sources_needs_no_compiler() {
    let root = tempfile::tempdir().expect("fixture");
    write(root.path(), &[], &["@react-navigation/stack"]);
    let result = discover(root.path()).expect("inventory");
    assert!(result.screens.is_empty());
    assert_eq!(
        result.limitations,
        ["No statically declared native screens found"]
    );
}
