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

#[test]
fn self_subpath_requires_an_installed_link_to_the_same_package_without_exports() {
    let dir = tempfile::tempdir().expect("temporary workspace");
    let ws = dir.path();
    let app = ws.join("apps/inventory");
    let entry = Path::new("src/page.tsx");
    write(&app, "package.json", r#"{"name":"@fixture/catalog"}"#);
    write(
        &app,
        "src/page.tsx",
        r#"import { Counter } from "@fixture/catalog/widgets/count"; export default function Page(){return <main><Counter/></main>}"#,
    );
    write(
        &app,
        "widgets/count/index.tsx",
        "export function Counter(){return <p>Inventory pending</p>}",
    );
    let count = || extract(&app, entry).expect("app map").components.len();
    assert_eq!(count(), 1);
    let links = ws.join("node_modules/@fixture");
    fs::create_dir_all(&links).expect("links");
    symlink(&app, links.join("catalog")).expect("hoisted self link");
    assert_eq!(count(), 2);
    assert_eq!(
        extract(ws, Path::new("apps/inventory/src/page.tsx"))
            .expect("workspace map")
            .components
            .len(),
        2
    );
    write(
        &app,
        "package.json",
        r#"{"name":"@fixture/catalog","exports":{}}"#,
    );
    assert_eq!(count(), 1);
    write(&app, "package.json", r#"{"name":"@fixture/catalog"}"#);
    write(
        ws,
        "unrelated/package.json",
        r#"{"name":"@fixture/catalog"}"#,
    );
    fs::create_dir_all(app.join("node_modules/@fixture")).expect("local links");
    symlink(
        ws.join("unrelated"),
        app.join("node_modules/@fixture/catalog"),
    )
    .expect("shadow link");
    assert_eq!(count(), 1);
}
