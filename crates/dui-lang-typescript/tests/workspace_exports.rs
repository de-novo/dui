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

#[test]
fn path_aliases_follow_each_importer_and_refresh_after_config_changes() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("project");
    write(
        &root,
        "entry.tsx",
        "import './north/Page'; import './south/Page'; import './island/Page';",
    );
    let config = |target: &str| {
        format!(
            r#"{{"compilerOptions":{{"baseUrl":"./ui","paths":{{"@tile/current":["{target}"]}}}}}}"#
        )
    };
    write(&root, "tsconfig.json", &config("should-not-cross-scope"));
    write(
        &root,
        "ui/should-not-cross-scope.tsx",
        "export function Tile(){return <b>Outer</b>}",
    );
    let page =
        "import {Tile} from '@tile/current'; export function Page(){return <main><Tile/></main>}";
    for region in ["north", "south", "island"] {
        write(&root, &format!("{region}/Page.tsx"), page);
    }
    write(&root, "north/tsconfig.json", &config("one"));
    write(&root, "south/jsconfig.json", &config("two"));
    write(&root, "island/tsconfig.json", "{}");
    for file in ["north/ui/one.tsx", "north/ui/three.tsx", "south/ui/two.tsx"] {
        write(&root, file, "export function Tile(){return <b>Tile</b>}");
    }
    let entry = Path::new("entry.tsx");
    let mut cache = ParseCache::default();
    let (model, _) = extract_incremental_watched(&root, entry, &mut cache, true).expect("map");
    let ids: Vec<_> = model.components.iter().map(|c| c.id.as_str()).collect();
    assert!(ids.contains(&"north/ui/one.tsx#Tile"));
    assert!(ids.contains(&"south/ui/two.tsx#Tile"));
    assert!(!ids.contains(&"ui/should-not-cross-scope.tsx#Tile"));
    write(&root, "north/tsconfig.json", &config("three"));
    let (warm, _) = extract_incremental_watched(&root, entry, &mut cache, true).expect("retarget");
    assert_eq!(warm, extract(&root, entry).expect("cold"));
    assert!(
        warm.components
            .iter()
            .any(|c| c.id == "north/ui/three.tsx#Tile")
    );
    assert!(
        !warm
            .components
            .iter()
            .any(|c| c.id == "north/ui/one.tsx#Tile")
    );
    write(
        temp.path(),
        "external.tsx",
        "export function Tile(){return <b>External</b>}",
    );
    write(&root, "north/tsconfig.json", &config("../../../external"));
    assert!(
        !extract(&root, entry)
            .expect("bounded")
            .components
            .iter()
            .any(|c| c.id.contains("external.tsx"))
    );
}

#[test]
fn relative_emitted_imports_choose_only_bounded_source_implementations() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().join("project");
    write(
        &root,
        "entry.tsx",
        "export {Frame} from './frame.part.js'; import './only.js'; import './types.js'; import '../outside.js';",
    );
    write(&root, "frame.part.js", "export const Frame = 'output';");
    write(
        &root,
        "frame.part.tsx",
        "export function Frame(){return <b>Frame</b>}",
    );
    write(&root, "only.js", "export const Only = 42;");
    write(&root, "only.js.tsx", "export function Wrong(){return <i/>}");
    write(
        &root,
        "types.d.ts",
        "export declare function Types(): unknown;",
    );
    write(
        temp.path(),
        "outside.tsx",
        "export function Outside(){return <i/>}",
    );
    let entry = Path::new("entry.tsx");
    let mut cache = ParseCache::default();
    let (first, _) = extract_incremental_watched(&root, entry, &mut cache, true).expect("map");
    assert!(first.files.iter().any(|f| f.path == "frame.part.tsx"));
    assert_eq!(first.files.len(), 2);
    assert_eq!(
        first
            .diagnostics
            .iter()
            .filter(|d| d.code == "unresolved-import")
            .count(),
        3
    );
    write(&root, "frame.part.ts", "export const Frame = 42;");
    let (changed, _) =
        extract_incremental_watched(&root, entry, &mut cache, true).expect("new preferred file");
    assert_eq!(changed, extract(&root, entry).expect("cold"));
    assert!(changed.files.iter().any(|f| f.path == "frame.part.ts"));
    assert!(!changed.files.iter().any(|f| f.path == "frame.part.tsx"));
}

#[test]
fn emitted_named_and_star_reexports_refresh_the_linked_component() {
    use dui_core::source_model::{Node, SourceModel};
    let temp = tempfile::tempdir().expect("fixture");
    let root = temp.path();
    write(
        root,
        "entry.tsx",
        "import {Named} from './named.js'; import {Icon} from './star.js'; export function NamedPage(){return <Named/>} export function StarPage(){return <Icon/>}",
    );
    write(root, "named.ts", "export {Icon as Named} from './color.js'");
    write(root, "star.ts", "export * from './color.js'");
    write(
        root,
        "color.tsx",
        "export function Icon(){return <span>Blue</span>}",
    );
    let entry = Path::new("entry.tsx");
    let mut cache = ParseCache::default();
    let check = |model: &SourceModel, expected: &str| {
        for name in ["NamedPage", "StarPage"] {
            let page = model
                .components
                .iter()
                .find(|c| c.name == name)
                .expect("page");
            let Node::Instance(link) = &page.root else {
                panic!("missing component link for {name}")
            };
            assert_eq!(link.component, expected);
        }
    };
    let mut measure = |expected: &str| {
        let (warm, _) = extract_incremental_watched(root, entry, &mut cache, true).expect("warm");
        assert_eq!(warm, extract(root, entry).expect("cold"));
        check(&warm, expected);
    };
    measure("color.tsx#Icon");
    write(
        root,
        "preferred.tsx",
        "export function Icon(){return <b>Gold</b>}",
    );
    write(root, "color.ts", "export {Icon} from './preferred.js'");
    measure("preferred.tsx#Icon");
    fs::rename(root.join("color.ts"), root.join("prior.txt")).expect("remove preferred target");
    measure("color.tsx#Icon");
}

#[test]
fn warm_alias_reexport_updates_even_when_both_targets_remain_reachable() {
    use dui_core::source_model::Node;
    let temp = tempfile::tempdir().expect("fixture");
    let root = temp.path();
    write(
        root,
        "entry.tsx",
        "import {Tile} from './barrel.js'; import './east'; import './west'; export function Page(){return <Tile/>}",
    );
    write(root, "barrel.ts", "export * from '@choice'");
    for dir in ["east", "west"] {
        write(
            root,
            &format!("{dir}.tsx"),
            "export function Tile(){return <b>Tile</b>}",
        );
    }
    let mut cache = ParseCache::default();
    for dir in ["east", "west"] {
        write(
            root,
            "tsconfig.json",
            &format!(r#"{{"compilerOptions":{{"paths":{{"@choice":["./{dir}.tsx"]}}}}}}"#),
        );
        let entry = Path::new("entry.tsx");
        let (warm, _) = extract_incremental_watched(root, entry, &mut cache, true).expect("map");
        assert_eq!(warm, extract(root, entry).expect("cold"));
        let page = warm
            .components
            .iter()
            .find(|c| c.name == "Page")
            .expect("page");
        assert!(
            matches!(&page.root, Node::Instance(instance) if instance.component == format!("{dir}.tsx#Tile"))
        );
    }
}

#[test]
fn member_built_css_sizes_an_escaped_utility_class() {
    let temp = tempfile::tempdir().expect("temporary workspace");
    let ws = temp.path().join("workspace");
    let app = ws.join("apps/web");
    write(&ws, "package.json", r#"{"workspaces":["apps/*"]}"#);
    write(&app, "package.json", r#"{"name":"@fixture/web"}"#);
    write(
        &app,
        "src/page.tsx",
        r#"export default function Page(){return <p><svg viewBox="0 0 24 24" className="size-(--mark)"><circle cx="12" cy="12" r="8"/></svg></p>}"#,
    );
    write(
        &app,
        "dist/assets/bundle.css",
        r#":root{--mark:22px}.size-\(--mark\){width:var(--mark);height:var(--mark)}"#,
    );
    let root = dui_lang_typescript::source_workspace(&app).expect("workspace root");
    let mut cache = ParseCache::for_source_root(&root, &app);
    let (model, _) =
        extract_incremental_watched(&root, Path::new("apps/web/src/page.tsx"), &mut cache, true)
            .expect("workspace model");
    let svg = model
        .components
        .iter()
        .flat_map(|component| {
            let mut nodes = vec![&component.root];
            let mut out = Vec::new();
            while let Some(node) = nodes.pop() {
                if let dui_core::source_model::Node::Element(element) = node {
                    if element.tag == "svg" {
                        out.push(element);
                    }
                }
                nodes.extend(node.children());
            }
            out
        })
        .next()
        .expect("svg node");
    for property in [
        dui_core::source_model::StyleProperty::Width,
        dui_core::source_model::StyleProperty::Height,
    ] {
        assert!(
            svg.style.iter().any(|declaration| {
                declaration.property == property
                    && declaration.value
                        == (dui_core::source_model::StyleValue::Length {
                            value: 22.,
                            unit: dui_core::source_model::LengthUnit::Px,
                        })
            }),
            "missing 22px {property:?}: {:#?}",
            svg.style
        );
    }
}
