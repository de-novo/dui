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
