use dui_lang_typescript::{ParseCache, extract, extract_incremental};
use std::{fs, path::Path};

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect("write");
}

fn fixture(root: &Path) {
    write(
        root,
        "src/main.tsx",
        r#"import { Child } from "./child";
export default function App() {
  return <main><Child /></main>;
}
"#,
    );
    write(
        root,
        "src/child.tsx",
        r#"export function Child() {
  return <p>before</p>;
}
"#,
    );
}

#[test]
fn dependency_edits_match_a_fresh_extraction() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fixture(root);
    let entry = root.join("src/main.tsx");
    let mut cache = ParseCache::default();
    let (initial, stats) = extract_incremental(root, &entry, &mut cache).expect("initial");
    assert!(stats.parsed.iter().any(|path| path == "src/child.tsx"));
    write(
        root,
        "src/child.tsx",
        r#"export function Child() {
  return <p>after dependency edit</p>;
}
"#,
    );
    let (incremental, _) = extract_incremental(root, &entry, &mut cache).expect("incremental");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(incremental, fresh);
    assert_ne!(incremental, initial);
}

#[test]
fn retained_router_calls_follow_the_current_imports_through_add_rename_and_delete() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    let entry = root.join("main.tsx");
    write(
        root,
        "main.tsx",
        r#"import { create, Router } from "router-package";
import Screen from "./screen";
const routes = [{ path: "/notes", component: Screen }];
export const app = create(routes);
export function View() { return <Router routes={[{ path: "/all", component: Screen }]} />; }"#,
    );
    let page = "export default function Screen() { return <main>read</main>; }";
    write(root, "screen/index.tsx", page);
    let mut cache = ParseCache::default();
    let mut check = |source: &str, reused: bool| {
        let (current, stats) = extract_incremental(root, &entry, &mut cache).expect("update");
        assert_eq!(current, extract(root, &entry).expect("fresh"));
        if reused {
            assert!(stats.reused.iter().any(|path| path == "main.tsx"));
        }
        for path in ["/notes", "/all"] {
            let screen = current
                .screens
                .iter()
                .find(|s| s.route.as_deref() == Some(path))
                .expect("screen");
            assert_eq!(screen.component, format!("{source}#Screen"));
        }
    };
    check("screen/index.tsx", false);
    check("screen/index.tsx", true);
    write(root, "screen.tsx", page);
    check("screen.tsx", true);
    fs::rename(root.join("screen.tsx"), root.join("moved.tsx")).expect("move");
    check("screen/index.tsx", true);
    fs::remove_file(root.join("moved.tsx")).expect("delete");
    check("screen/index.tsx", true);
}

#[test]
fn newly_added_imports_match_a_fresh_extraction() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fixture(root);
    let entry = root.join("src/main.tsx");
    let mut cache = ParseCache::default();
    extract_incremental(root, &entry, &mut cache).expect("initial");
    write(
        root,
        "src/main.tsx",
        r#"import { Child } from "./child";
import { Added } from "./added";
export default function App() {
  return <main><Child /><Added /></main>;
}
"#,
    );
    write(
        root,
        "src/added.tsx",
        r#"export function Added() {
  return <span>new file visible</span>;
}
"#,
    );
    let (incremental, _) = extract_incremental(root, &entry, &mut cache).expect("incremental");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(incremental, fresh);
}

#[test]
fn global_css_edits_match_a_fresh_extraction() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fixture(root);
    write(root, "src/index.css", "p { color: red; }\n");
    write(
        root,
        "src/main.tsx",
        r#"import "./index.css";
import { Child } from "./child";
export default function App() {
  return <main><Child /></main>;
}
"#,
    );
    let entry = root.join("src/main.tsx");
    let mut cache = ParseCache::default();
    extract_incremental(root, &entry, &mut cache).expect("initial");
    write(root, "src/index.css", "p { color: blue; }\n");
    let (incremental, _) = extract_incremental(root, &entry, &mut cache).expect("incremental");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(incremental, fresh);
}

#[test]
fn unchanged_files_are_reused_without_reparsing() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fixture(root);
    let entry = root.join("src/main.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    let (again, stats) = extract_incremental(root, &entry, &mut cache).expect("again");
    assert_eq!(again, initial);
    assert!(
        stats.parsed.is_empty(),
        "unexpected parses: {:?}",
        stats.parsed
    );
    assert!(stats.reused.iter().any(|path| path == "src/main.tsx"));
    assert!(stats.reused.iter().any(|path| path == "src/child.tsx"));
}

#[test]
fn rapid_same_size_edits_match_a_fresh_extraction() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    fixture(root);
    let entry = root.join("src/main.tsx");
    let mut cache = ParseCache::default();
    extract_incremental(root, &entry, &mut cache).expect("initial");
    for marker in ["aaaa", "bbbb", "cccc", "dddd", "eeee", "ffff"] {
        write(
            root,
            "src/child.tsx",
            &format!(
                r#"export function Child() {{
  return <p>{marker}</p>;
}}
"#
            ),
        );
        let (incremental, stats) =
            extract_incremental(root, &entry, &mut cache).expect("incremental");
        let fresh = extract(root, &entry).expect("fresh");
        assert_eq!(incremental, fresh, "same-size edit {marker} was stale");
        assert!(
            stats.parsed.iter().any(|path| path == "src/child.tsx"),
            "same-size edit {marker} did not reparse: {:?}",
            stats.parsed
        );
    }
}

#[test]
fn dynamic_imports_are_discovered_and_tracked() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    write(
        root,
        "src/main.tsx",
        r#"const Child = React.lazy(() => import /* deferred */ ( "./child" ));
export default function App() {
  return <main><Child /></main>;
}
"#,
    );
    write(
        root,
        "src/child.tsx",
        r#"export function Child() {
  return <p>lazy before</p>;
}
"#,
    );
    let entry = root.join("src/main.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    let main = initial
        .files
        .iter()
        .find(|file| file.path == "src/main.tsx")
        .expect("main file");
    assert!(main.imports.iter().any(|path| path == "src/child.tsx"));
    write(
        root,
        "src/child.tsx",
        r#"export function Child() {
  return <p>lazy after</p>;
}
"#,
    );
    let (incremental, _) = extract_incremental(root, &entry, &mut cache).expect("incremental");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(incremental, fresh);
}

#[test]
fn dynamic_aliases_follow_a_new_target_without_reparsing_the_importer() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    write(
        root,
        "main.tsx",
        r#"const { Child } = await import("./child");
export default function App() { return <main><Child /><Child /></main>; }"#,
    );
    let child = "export function Child() { return <p>lazy</p>; }";
    write(root, "child/index.tsx", child);
    let entry = root.join("main.tsx");
    let mut cache = ParseCache::default();
    let (before, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    write(root, "child.tsx", child);
    let (after, stats) = extract_incremental(root, &entry, &mut cache).expect("new target");
    assert!(stats.reused.iter().any(|path| path == "main.tsx"));
    for (model, target) in [
        (&before, "child/index.tsx#Child"),
        (&after, "child.tsx#Child"),
    ] {
        use dui_core::source_model::Node;
        let app = model.component("main.tsx#App").expect("app");
        let Node::Element(main) = &app.root else {
            panic!("expected main element");
        };
        assert_eq!(main.children.len(), 2);
        for child in &main.children {
            assert!(matches!(child, Node::Instance(instance) if instance.component == target));
        }
    }
    assert_eq!(after, extract(root, &entry).expect("fresh"));
}

#[test]
fn dependency_prop_signature_edits_invalidate_dependent_renders() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    write(
        root,
        "src/main.tsx",
        r#"import { Child } from "./child";
export default function App() {
  return <main><Child label="visible" /></main>;
}
"#,
    );
    write(
        root,
        "src/child.tsx",
        r#"export function Child({ label }: { label: string }) {
  return <p>{label}</p>;
}
"#,
    );
    let entry = root.join("src/main.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    write(
        root,
        "src/child.tsx",
        r#"export function Child({ text }: { text: string }) {
  return <p>{text}</p>;
}
"#,
    );
    let (incremental, _) = extract_incremental(root, &entry, &mut cache).expect("incremental");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(incremental, fresh);
    assert_ne!(incremental, initial);
}

#[test]
fn bare_project_imports_resolve_without_external_package_diagnostics() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    write(
        root,
        "src/main.tsx",
        r#"import React from 'react';
import { Child } from 'src/child';
export default function App() {
  return <main><Child /></main>;
}
"#,
    );
    write(
        root,
        "src/child.tsx",
        r#"export function Child() {
  return <p>root relative</p>;
}
"#,
    );
    let model = extract(root, &root.join("src/main.tsx")).expect("extract");
    let main = model
        .files
        .iter()
        .find(|file| file.path == "src/main.tsx")
        .expect("main file");
    assert!(main.imports.iter().any(|path| path == "src/child.tsx"));
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unresolved-import"
                && diagnostic.message == "react"),
        "external package import became a project diagnostic: {:?}",
        model.diagnostics
    );
}

#[test]
fn catalog_edits_including_invalid_and_restored_json_match_cold_extraction() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    write(
        root,
        "App.tsx",
        r#"import { useShelf } from './hook';
export default function App() { const {t}=useShelf(); return <h1>{t("empty")}</h1>; }"#,
    );
    write(
        root,
        "hook.ts",
        r#"import notes from './notes.json';
const catalog={en:{main:notes}}; export function useShelf() { return {t:(k:string)=>catalog["en"]["main"][k]}; }"#,
    );
    let mut cache = ParseCache::default();
    for value in [
        r#"{"empty":"First"}"#,
        r#"{"empty":"Other"}"#,
        "{",
        r#"{"empty":"Restored"}"#,
    ] {
        write(root, "notes.json", value);
        let entry = root.join("App.tsx");
        let (model, _) =
            dui_lang_typescript::extract_incremental_watched(root, &entry, &mut cache, false)
                .expect("warm");
        assert_eq!(model, extract(root, &entry).expect("cold"));
        if let Ok(catalog) = serde_json::from_str::<serde_json::Value>(value) {
            assert!(
                serde_json::to_string(&model.components)
                    .expect("components")
                    .contains(catalog["empty"].as_str().expect("message"))
            );
            assert!(
                model
                    .files
                    .iter()
                    .any(|f| f.path == "hook.ts" && f.imports.iter().any(|p| p == "notes.json"))
            );
        }
    }
}

#[test]
fn project_catalog_previews_declared_locale_and_tracks_exact_input_files() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    write(
        root,
        "i18n.json",
        r#"{"$schema":"https://lingo.dev/schema/i18n.json","locale":{"source":"es","targets":["nl"]},"buckets":{"json":{"include":["copy/[locale]/shelf.json"]}}}"#,
    );
    write(root, "copy/es/shelf.json", r#"{"nothing":"Sin libros"}"#);
    write(root, "copy/nl/shelf.json", r#"{"nothing":"Geen boeken"}"#);
    write(
        root,
        "App.tsx",
        r#"import {useTranslation as useCopy} from "react-i18next";
    export default function Shelf(){const {t: translate}=useCopy("shelf");return <section><h1>{translate("nothing")}</h1><p>{translate("absent")}</p></section>;}"#,
    );
    let entry = root.join("App.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    let component = &initial.components[0];
    let locale = component
        .slots
        .iter()
        .find(|s| s.name == "$previewLocale")
        .expect("locale");
    assert!(
        matches!(&locale.initial,Some(dui_core::source_model::Expr::Literal{value}) if value=="es")
    );
    let serialized = serde_json::to_string(&component.root).expect("serialize");
    assert!(serialized.contains("Sin libros") && serialized.contains("Geen boeken"));
    assert!(
        initial
            .diagnostics
            .iter()
            .any(|d| d.code == "unresolved-translation" && d.message.contains("absent"))
    );
    write(root, "copy/es/shelf.json", r#"{"nothing":"Estante vacío"}"#);
    let (warm, _) = extract_incremental(root, &entry, &mut cache).expect("warm");
    assert_eq!(warm, extract(root, &entry).expect("fresh"));
    assert_ne!(warm, initial);
}

#[test]
fn preview_uses_only_the_returned_translator_and_its_resource_coordinates() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    write(
        root,
        "i18n.json",
        r#"{"$schema":"https://lingo.dev/schema/i18n.json","locale":{"source":"en","targets":["nl"]},"buckets":{"json":{"include":["locales/[locale]/library.json"]}}}"#,
    );
    write(
        root,
        "locales/en/library.json",
        r#"{"title":"English books"}"#,
    );
    write(
        root,
        "locales/nl/library.json",
        r#"{"title":"Nederlandse boeken"}"#,
    );
    for (name, body, expected) in [
        (
            "Fixed",
            "return {t: i.getFixedT('nl','library')};",
            Some("Nederlandse boeken"),
        ),
        ("Elsewhere", "return {t: i.getFixedT('nl','admin')};", None),
        (
            "Prefix",
            "return {t: i.getFixedT('nl','library','staff')};",
            None,
        ),
        (
            "Competing",
            "if (flag) return {t: custom};return {t: i.getFixedT('nl','library')};",
            None,
        ),
        (
            "Unrelated",
            "const hidden={t: i.getFixedT('nl','library')};return {t: other};",
            None,
        ),
    ] {
        write(
            root,
            "hook.ts",
            &format!(
                "import {{createInstance}} from 'i18next';export function useLabels(){{const i=createInstance();{body}}}"
            ),
        );
        write(
            root,
            "App.tsx",
            &format!(
                "import {{useLabels}} from './hook';export default function {name}(){{const {{t}}=useLabels();return <h1>{{t('title')}}</h1>}}"
            ),
        );
        let m = extract(root, &root.join("App.tsx")).expect("model");
        let view = serde_json::to_string(&m.components[0].root).expect("serialize");
        assert!(!view.contains("English books"), "{name}");
        if let Some(label) = expected {
            assert!(view.contains(label), "{name}: {view}")
        } else {
            assert!(!view.contains("Nederlandse boeken"), "{name}");
            assert!(
                m.diagnostics
                    .iter()
                    .any(|d| d.code == "unresolved-translation"),
                "{name}"
            );
        }
    }
}

#[test]
fn one_catalog_key_edit_matches_cold_and_leaves_sibling_text() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    write(
        root,
        "i18n.json",
        r#"{"$schema":"https://lingo.dev/schema/i18n.json","locale":{"source":"en","targets":["nl"]},"buckets":{"json":{"include":["locales/[locale]/common.json"]}}}"#,
    );
    write(
        root,
        "locales/en/common.json",
        r#"{"title":"English title","note":"English note"}"#,
    );
    write(
        root,
        "locales/nl/common.json",
        r#"{"title":"Nederlandse titel","note":"Nederlandse notitie"}"#,
    );
    write(
        root,
        "App.tsx",
        r#"import {useTranslation} from "react-i18next";
export function Heading(){const {t}=useTranslation("common");return <h1>{t("title")}</h1>;}
export function Aside(){const {t}=useTranslation("common");return <p>{t("note")}</p>;}
export function Dynamic(props:{name:string}){const {t}=useTranslation("common");return <p>{t(props.name)}</p>;}
"#,
    );
    let entry = root.join("App.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    let root_of = |model: &dui_core::source_model::SourceModel, name: &str| {
        serde_json::to_string(
            &model
                .components
                .iter()
                .find(|component| component.name == name)
                .unwrap_or_else(|| panic!("{name}"))
                .root,
        )
        .expect("json")
    };
    let initial_aside = root_of(&initial, "Aside");
    write(
        root,
        "locales/en/common.json",
        r#"{"title":"Updated title","note":"English note"}"#,
    );
    write(
        root,
        "locales/nl/common.json",
        r#"{"title":"Bijgewerkte titel","note":"Nederlandse notitie"}"#,
    );
    let (warm, _) = extract_incremental(root, &entry, &mut cache).expect("warm");
    let cold = extract(root, &entry).expect("cold");
    assert_eq!(warm, cold);
    assert_eq!(root_of(&warm, "Aside"), initial_aside);
    assert_ne!(root_of(&warm, "Heading"), root_of(&initial, "Heading"));
    assert!(root_of(&warm, "Heading").contains("Updated title"));
    assert!(root_of(&warm, "Heading").contains("Bijgewerkte titel"));
    write(root, "locales/en/common.json", "{");
    let (broken, _) = extract_incremental(root, &entry, &mut cache).expect("broken");
    assert_eq!(broken, extract(root, &entry).expect("broken cold"));
    write(
        root,
        "locales/en/common.json",
        r#"{"title":"Updated title","note":"English note"}"#,
    );
    let (restored, _) = extract_incremental(root, &entry, &mut cache).expect("restored");
    assert_eq!(restored, extract(root, &entry).expect("restored cold"));
    assert!(root_of(&restored, "Heading").contains("Updated title"));
    assert_eq!(root_of(&restored, "Aside"), initial_aside);
}

#[test]
fn catalog_key_presence_dynamic_sibling_and_recovery_match_cold() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    let config = r#"{"$schema":"https://lingo.dev/schema/i18n.json","locale":{"source":"en","targets":["nl"]},"buckets":{"json":{"include":["locales/[locale]/common.json"]}}}"#;
    write(root, "i18n.json", config);
    write(
        root,
        "hook.ts",
        "import {createInstance} from 'i18next';export function useLabels(){const i=createInstance();return {t: i.getFixedT('nl','common')};}",
    );
    write(
        root,
        "App.tsx",
        r#"import {useTranslation} from "react-i18next";
import {useLabels} from "./hook";
export function Heading(){const {t}=useTranslation("common");return <h1>{t("title")}</h1>;}
export function Aside(){const {t}=useTranslation("common");return <p>{t("note")}</p>;}
export function Mixed(props:{name:string}){const {t}=useTranslation("common");return <div><h1>{t("title")}</h1><p>{t(props.name)}</p></div>;}
export function Dynamic(props:{name:string}){const {t}=useTranslation("common");return <p>{t(props.name)}</p>;}
export function Interpolated(props:{name:string}){const {t}=useTranslation("common");return <p>{t("title",{name:props.name})}</p>;}
export function FixedTitle(){const {t}=useLabels();return <h1>{t("title")}</h1>;}
"#,
    );
    let entry = root.join("App.tsx");
    let mut cache = ParseCache::default();
    let root_of = |model: &dui_core::source_model::SourceModel, name: &str| {
        serde_json::to_string(
            &model
                .components
                .iter()
                .find(|component| component.name == name)
                .unwrap_or_else(|| panic!("{name}"))
                .root,
        )
        .expect("json")
    };
    let catalogs = |en: &str, nl: &str| {
        write(root, "locales/en/common.json", en);
        write(root, "locales/nl/common.json", nl);
    };
    let warm_cold = |cache: &mut ParseCache| {
        let (warm, _) = extract_incremental(root, &entry, cache).expect("warm");
        let cold = extract(root, &entry).expect("cold");
        assert_eq!(warm, cold);
        warm
    };
    catalogs(
        r#"{"note":"English note","spare":"spare-en"}"#,
        r#"{"note":"Nederlandse notitie","spare":"spare-nl"}"#,
    );
    let missing = warm_cold(&mut cache);
    let missing_heading = root_of(&missing, "Heading");
    let missing_fixed = root_of(&missing, "FixedTitle");
    let missing_aside = root_of(&missing, "Aside");
    let missing_dynamic = root_of(&missing, "Dynamic");
    let missing_interpolated = root_of(&missing, "Interpolated");
    let missing_mixed = root_of(&missing, "Mixed");
    assert!(missing_heading.contains("Unresolved translation: title"));
    assert!(missing_fixed.contains("Unresolved translation: title"));
    assert!(missing_interpolated.contains("Unresolved translation: title"));
    assert!(missing_dynamic.contains("Unresolved translation: dynamic key"));
    assert!(missing_mixed.contains("Unresolved translation: dynamic key"));
    assert!(missing_aside.contains("English note"));
    catalogs(
        r#"{"title":"","note":"English note","spare":"spare-en"}"#,
        r#"{"title":"","note":"Nederlandse notitie","spare":"spare-nl"}"#,
    );
    let empty = warm_cold(&mut cache);
    let empty_heading = root_of(&empty, "Heading");
    let empty_fixed = root_of(&empty, "FixedTitle");
    let empty_mixed = root_of(&empty, "Mixed");
    assert_ne!(empty_heading, missing_heading);
    assert!(empty_heading.contains("\"en\":\"\"") && empty_heading.contains("\"nl\":\"\""));
    assert!(!empty_heading.contains("Unresolved translation: title"));
    assert_ne!(empty_fixed, missing_fixed);
    assert!(empty_fixed.contains("\"value\":\"\""));
    assert!(!empty_fixed.contains("Unresolved translation: title"));
    assert_ne!(empty_mixed, missing_mixed);
    assert!(empty_mixed.contains("\"en\":\"\""));
    assert!(empty_mixed.contains("Unresolved translation: dynamic key"));
    assert_eq!(root_of(&empty, "Aside"), missing_aside);
    assert_eq!(root_of(&empty, "Dynamic"), missing_dynamic);
    assert_eq!(root_of(&empty, "Interpolated"), missing_interpolated);
    catalogs(
        r#"{"title":0,"note":"English note","spare":"spare-en"}"#,
        r#"{"title":0,"note":"Nederlandse notitie","spare":"spare-nl"}"#,
    );
    let number = warm_cold(&mut cache);
    assert_ne!(root_of(&number, "Heading"), empty_heading);
    assert!(root_of(&number, "Heading").contains("Unresolved translation: title"));
    assert!(root_of(&number, "FixedTitle").contains("Unresolved translation: title"));
    assert_eq!(root_of(&number, "Aside"), missing_aside);
    assert_eq!(root_of(&number, "Dynamic"), missing_dynamic);
    assert_eq!(root_of(&number, "Interpolated"), missing_interpolated);
    catalogs(
        r#"{"note":"English note","spare":"spare-en"}"#,
        r#"{"note":"Nederlandse notitie","spare":"spare-nl"}"#,
    );
    let removed = warm_cold(&mut cache);
    assert_eq!(root_of(&removed, "Heading"), missing_heading);
    assert_eq!(root_of(&removed, "FixedTitle"), missing_fixed);
    assert_eq!(root_of(&removed, "Mixed"), missing_mixed);
    assert_eq!(root_of(&removed, "Aside"), missing_aside);
    assert_eq!(root_of(&removed, "Dynamic"), missing_dynamic);
    catalogs(
        r#"{"title":"Hello {name}","note":"English note","spare":"spare-en"}"#,
        r#"{"title":"Hallo {name}","note":"Nederlandse notitie","spare":"spare-nl"}"#,
    );
    let braces = warm_cold(&mut cache);
    assert!(root_of(&braces, "Heading").contains("Unresolved translation: title"));
    assert!(!root_of(&braces, "Heading").contains("Hello {name}"));
    assert!(root_of(&braces, "FixedTitle").contains("Unresolved translation: title"));
    assert!(!root_of(&braces, "FixedTitle").contains("Hallo {name}"));
    assert_eq!(root_of(&braces, "Interpolated"), missing_interpolated);
    assert_eq!(root_of(&braces, "Dynamic"), missing_dynamic);
    assert_eq!(root_of(&braces, "Aside"), missing_aside);
    catalogs(
        r#"{"title":"Updated title","note":"English note","spare":"spare-en"}"#,
        r#"{"title":"Bijgewerkte titel","note":"Nederlandse notitie","spare":"spare-nl"}"#,
    );
    let valued = warm_cold(&mut cache);
    let valued_heading = root_of(&valued, "Heading");
    let valued_fixed = root_of(&valued, "FixedTitle");
    let valued_mixed = root_of(&valued, "Mixed");
    assert!(
        valued_heading.contains("Updated title") && valued_heading.contains("Bijgewerkte titel")
    );
    assert!(valued_fixed.contains("Bijgewerkte titel"));
    assert!(!valued_fixed.contains("Updated title"));
    assert!(valued_mixed.contains("Updated title"));
    assert!(valued_mixed.contains("Unresolved translation: dynamic key"));
    assert!(!root_of(&valued, "Interpolated").contains("Updated title"));
    assert_eq!(root_of(&valued, "Interpolated"), missing_interpolated);
    assert_eq!(root_of(&valued, "Dynamic"), missing_dynamic);
    assert_eq!(root_of(&valued, "Aside"), missing_aside);
    catalogs(
        r#"{"title":"Updated title","note":"English note","spare":"other-en"}"#,
        r#"{"title":"Bijgewerkte titel","note":"Nederlandse notitie","spare":"other-nl"}"#,
    );
    let unrelated = warm_cold(&mut cache);
    assert_eq!(root_of(&unrelated, "Heading"), valued_heading);
    assert_eq!(root_of(&unrelated, "FixedTitle"), valued_fixed);
    assert_eq!(root_of(&unrelated, "Mixed"), valued_mixed);
    assert_eq!(root_of(&unrelated, "Aside"), missing_aside);
    assert_eq!(root_of(&unrelated, "Dynamic"), missing_dynamic);
    assert_eq!(root_of(&unrelated, "Interpolated"), missing_interpolated);
    write(root, "locales/en/common.json", "{");
    let broken = warm_cold(&mut cache);
    assert_eq!(root_of(&broken, "Dynamic"), missing_dynamic);
    assert!(root_of(&broken, "FixedTitle").contains("Bijgewerkte titel"));
    catalogs(
        r#"{"title":"Updated title","note":"English note","spare":"other-en"}"#,
        r#"{"title":"Bijgewerkte titel","note":"Nederlandse notitie","spare":"other-nl"}"#,
    );
    let recovered = warm_cold(&mut cache);
    assert_eq!(root_of(&recovered, "Heading"), valued_heading);
    assert_eq!(root_of(&recovered, "FixedTitle"), valued_fixed);
    assert_eq!(root_of(&recovered, "Mixed"), valued_mixed);
    assert_eq!(root_of(&recovered, "Aside"), missing_aside);
    assert_eq!(root_of(&recovered, "Dynamic"), missing_dynamic);
    write(root, "i18n.json", "{");
    let unconfigured = warm_cold(&mut cache);
    assert!(!root_of(&unconfigured, "Heading").contains("Updated title"));
    assert!(!root_of(&unconfigured, "FixedTitle").contains("Bijgewerkte titel"));
    write(root, "i18n.json", config);
    let configured = warm_cold(&mut cache);
    assert_eq!(root_of(&configured, "Heading"), valued_heading);
    assert_eq!(root_of(&configured, "FixedTitle"), valued_fixed);
    assert_eq!(root_of(&configured, "Mixed"), valued_mixed);
    assert_eq!(root_of(&configured, "Dynamic"), missing_dynamic);
    assert_eq!(root_of(&configured, "Interpolated"), missing_interpolated);
    assert_eq!(root_of(&configured, "Aside"), missing_aside);
}

#[test]
fn jsx_const_edits_match_a_fresh_extraction() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    let source = r#"function SubmitControl({
  children,
  stacked = false,
}: {
  children?: React.ReactNode;
  stacked?: boolean;
}) {
  const mark = <>{children}<small>!</small></>;
  const echo = <>{mark}</>;
  return <button>{stacked ? <strong>{mark}{echo}</strong> : mark}</button>;
}
export default function NoticePage() {
  return <section><SubmitControl>Send notice</SubmitControl><SubmitControl stacked>Send notice</SubmitControl></section>;
}
"#;
    write(root, "src/App.tsx", source);
    let entry = root.join("src/App.tsx");
    let mut cache = ParseCache::default();
    let (cold, _) = extract_incremental(root, &entry, &mut cache).expect("cold");
    let (warm, stats) = extract_incremental(root, &entry, &mut cache).expect("warm");
    assert!(stats.parsed.is_empty(), "unchanged source reused the parse");
    assert_eq!(warm, cold);
    let edited = source.replace("Send notice", "Send notice 09");
    write(root, "src/App.tsx", &edited);
    let (updated, _) = extract_incremental(root, &entry, &mut cache).expect("edited");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(updated, fresh);
    assert_ne!(updated, cold);
    let cold_json = serde_json::to_string(&cold).expect("cold json");
    let page = serde_json::to_string(&updated).expect("json");
    assert!(cold_json.contains("Send notice"));
    assert!(!cold_json.contains("Send notice 09"));
    assert!(page.contains("Send notice 09"));
}

#[test]
fn mutation_sites_follow_source_edits_without_crossing_files() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path();
    let entry = root.join("src/main.tsx");
    write(
        root,
        "src/main.tsx",
        r#"import A from "./a"; import B from "./b";
export default function App() { return <main><A /><B /></main>; }"#,
    );
    let source = r#"export default function List() {
        const rows = [];
        rows.push(1);
        return <p>{rows.length}</p>;
    }"#;
    let unchanged = source.replace("rows.push(1);", "rows.slice();");
    let mut cache = ParseCache::default();
    for (a, b, expected) in [
        (source, unchanged.as_str(), "src/a.tsx"),
        (unchanged.as_str(), source, "src/b.tsx"),
    ] {
        write(root, "src/a.tsx", a);
        write(root, "src/b.tsx", b);
        let (updated, _) = extract_incremental(root, &entry, &mut cache).expect("edited");
        let (warm, stats) = extract_incremental(root, &entry, &mut cache).expect("warm");
        assert!(stats.parsed.is_empty());
        assert_eq!(warm, updated);
        assert_eq!(updated, extract(root, &entry).expect("fresh"));
        let writes = updated
            .diagnostics
            .iter()
            .filter(|d| d.code == "unrepresentable-mutation")
            .map(|d| d.location.as_ref().expect("site").file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(writes, [expected]);
    }
}
