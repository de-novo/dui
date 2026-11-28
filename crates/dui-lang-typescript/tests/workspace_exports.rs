//! A first-party workspace package and an alternate implementation with the same export.
#![cfg(unix)]
use dui_lang_typescript::{ParseCache, extract, extract_incremental_watched};
use std::{fs, os::unix::fs::symlink, path::Path};

fn write(root: &Path, name: &str, contents: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().expect("parent")).expect("fixture directory");
    fs::write(path, contents).expect("fixture file");
}

#[test]
fn declared_workspace_export_refreshes_after_edits_and_stays_inside_project() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("workspace");
    let item = "@sample/cards";
    let manifest_path = "packages/cards/package.json";
    let export =
        |target: &str| format!(r#"{{"name":"@sample/cards","exports":{{"./status":{target}}}}}"#);
    write(
        &root,
        "app/package.json",
        r#"{"dependencies":{"@sample/cards":"workspace:*"}}"#,
    );
    write(
        &root,
        "app/page.tsx",
        r#"import {Status} from "@sample/cards/status"; export default function Page(){return <main><Status/></main>}"#,
    );
    write(
        &root,
        "packages/cards/one.tsx",
        r#"export function Status(){return <p>Ready</p>}"#,
    );
    write(
        &root,
        "packages/cards/two.tsx",
        r#"export function Status(){return <p>Waiting</p>}"#,
    );
    write(&root, manifest_path, &export(r#""./one.tsx""#));
    fs::create_dir_all(root.join("node_modules/@sample")).expect("scope");
    symlink(
        root.join("packages/cards"),
        root.join("node_modules").join(item),
    )
    .expect("workspace link");
    let entry = Path::new("app/page.tsx");
    let mut cache = ParseCache::default();
    let (first, _) =
        extract_incremental_watched(&root, entry, &mut cache, true).expect("first model");
    assert_eq!(first.components.len(), 2);
    write(
        &root,
        "packages/cards/one.tsx",
        r#"export function Status(){return <strong>Finished</strong>}"#,
    );
    let (updated, _) =
        extract_incremental_watched(&root, entry, &mut cache, false).expect("component edit");
    assert_eq!(updated, extract(&root, entry).expect("cold"));
    assert_ne!(first, updated);
    write(&root, manifest_path, &export(r#""./two.tsx""#));
    let (updated, _) =
        extract_incremental_watched(&root, entry, &mut cache, true).expect("redirected");
    assert_eq!(updated, extract(&root, entry).expect("cold"));
    assert!(
        updated
            .files
            .iter()
            .any(|f| f.path == "packages/cards/two.tsx")
    );
    assert!(
        !updated
            .files
            .iter()
            .any(|f| f.path == "packages/cards/one.tsx")
    );
    write(
        temp.path(),
        "outside.tsx",
        r#"export function Status(){return <p>Outside</p>}"#,
    );
    symlink(
        temp.path().join("outside.tsx"),
        root.join("packages/cards/outside.tsx"),
    )
    .expect("external link");
    for target in [
        r#""./outside.tsx""#,
        r#"{"browser":"./two.tsx","default":"./one.tsx"}"#,
        r#""../cards/one.tsx""#,
        r#""./*.tsx""#,
    ] {
        write(&root, manifest_path, &export(target));
        assert_eq!(
            extract(&root, entry)
                .expect("bounded model")
                .components
                .len(),
            1
        );
    }
    write(
        &root,
        manifest_path,
        r#"{"name":"@sample/cards","exports":{"./status":"./one.tsx","default":"./two.tsx"}}"#,
    );
    assert_eq!(
        extract(&root, entry)
            .expect("invalid mixed map")
            .components
            .len(),
        1
    );
    write(&root, manifest_path, &export(r#""./one.tsx""#));
    write(
        &root,
        "app/package.json",
        r#"{"dependencies":{"@sample/cards":"1.0.0"}}"#,
    );
    assert_eq!(
        extract(&root, entry)
            .expect("external dependency")
            .components
            .len(),
        1
    );
}

#[test]
fn rest_forwarding_to_resolved_leaf_keeps_its_closed_prop_signature() {
    let root = tempfile::tempdir().expect("tempdir");
    write(
        root.path(),
        "leaf.tsx",
        r#"export function Label({name}: {name?: string}) { return <p>{name}</p>; }"#,
    );
    write(
        root.path(),
        "view.tsx",
        r#"import {Label} from "./leaf"; export default function Wrap({mode,...input}: {mode:string; name?:string}) { return <Label {...input}/>; }"#,
    );
    let model = extract(root.path(), Path::new("view.tsx")).expect("closed leaf instance");
    assert_eq!(model.components.len(), 2);
}
