use dui_core::source_model::{self as m, Expr, Language, Origin};
use dui_lang_typescript::{ParseCache, extract, extract_incremental};
use std::{fs, path::Path};

const SCRIPT: &str = "paraglide-js compile --project project.inlang --outdir src/generated --strategy localStorage baseLocale --emit-ts-declarations";
const MODULE: &str =
    "https://cdn.jsdelivr.net/npm/@inlang/plugin-message-format@4.0.0/dist/index.js";

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect("write");
}

fn settings(module: &str, pattern: &str) -> String {
    format!(
        r#"{{"baseLocale":"en","locales":["en","nl"],"modules":["{module}"],"plugin.inlang.messageFormat":{{"pathPattern":"{pattern}"}}}}"#
    )
}

fn shelf(root: &Path, page: &str) {
    write(
        root,
        "package.json",
        &format!(r#"{{"scripts":{{"compile":"{SCRIPT}"}}}}"#),
    );
    write(
        root,
        "project.inlang/settings.json",
        &settings(MODULE, "./messages/{locale}.json"),
    );
    write(
        root,
        "messages/en.json",
        r#"{"shelf.closed":"The shelf is closed","shelf.retry":"Retry","shelf.named":"Hello {name}","shelf":{"closed":"NESTED"}}"#,
    );
    write(
        root,
        "messages/nl.json",
        r#"{"shelf.closed":"De plank is gesloten","shelf.retry":"Opnieuw","shelf.named":"Hallo {name}"}"#,
    );
    write(
        root,
        "src/labels.ts",
        "export * as labels from './generated/messages.js';\n",
    );
    write(
        root,
        "src/App.tsx",
        &format!(
            "import {{ labels }} from \"./labels\";\nexport default function Page() {{\n  return {page};\n}}\n"
        ),
    );
}

fn extract_page(root: &Path) -> m::SourceModel {
    extract(root, &root.join("src/App.tsx")).expect("extract")
}

fn component<'a>(model: &'a m::SourceModel) -> &'a m::Component {
    model
        .components
        .iter()
        .find(|component| component.name == "Page")
        .expect("Page")
}

fn root_json(model: &m::SourceModel) -> String {
    serde_json::to_string(&component(model).root).expect("root")
}

fn slot<'a>(model: &'a m::SourceModel) -> &'a m::Slot {
    component(model)
        .slots
        .iter()
        .find(|slot| slot.name == "$previewLocale")
        .expect("preview locale")
}

fn has_diagnostic(model: &m::SourceModel, needle: &str) -> bool {
    model.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "unresolved-translation" && diagnostic.message.contains(needle)
    })
}

#[test]
fn declared_namespace_previews_base_locale_and_tracks_catalog_files() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    shelf(
        root,
        r#"<section><h1>{labels["shelf.closed"]()}</h1><button type="button">{labels["shelf.retry"]()}</button></section>"#,
    );
    write(
        root,
        "src/generated/messages.js",
        "export const trick = \"NOT_THE_MESSAGE EXECUTED DECOY\";\n",
    );
    write(
        root,
        "src/generated/messages.d.ts",
        "export const trick: string;\n",
    );
    write(
        root,
        "src/generated/messages.ts",
        "export const trick = \"NOT_THE_MESSAGE\";\n",
    );
    let model = extract_page(root);
    let view = root_json(&model);
    assert!(view.contains("The shelf is closed"), "{view}");
    assert!(view.contains("De plank is gesloten"), "{view}");
    assert!(view.contains("Retry") && view.contains("Opnieuw"), "{view}");
    assert!(view.contains("\"kind\":\"index\""), "{view}");
    assert!(!view.contains("NOT_THE_MESSAGE"), "{view}");
    assert!(!view.contains("EXECUTED"), "{view}");
    assert!(!view.contains("DECOY"), "{view}");
    assert!(!view.contains("NESTED"), "{view}");
    assert!(!view.contains("Hello {name}"), "{view}");
    let locale = slot(&model);
    assert_eq!(locale.origin, Origin::Inferred);
    assert!(
        matches!(&locale.initial, Some(Expr::Literal { value }) if value == "en"),
        "{locale:?}"
    );
    let source = locale.source.as_deref().expect("slot source");
    assert!(source.contains("settings.json#/baseLocale"), "{source}");
    assert!(source.contains("localStorage"), "{source}");
    assert!(!source.contains("i18n.json#/locale/source"), "{source}");
    assert!(has_diagnostic(
        &model,
        "Static translation preview uses baseLocale en; the localStorage runtime locale is unresolved."
    ));
    assert!(
        model
            .files
            .iter()
            .any(|file| { file.path == "messages/en.json" && file.language == Language::Json })
    );
    assert!(
        model
            .files
            .iter()
            .any(|file| file.path == "messages/nl.json")
    );
    assert!(
        model
            .files
            .iter()
            .any(|file| file.path == "project.inlang/settings.json")
    );
    assert!(model.files.iter().any(|file| file.path == "package.json"));
    assert!(
        model.files.iter().all(
            |file| !file.path.ends_with("messages.js") && !file.path.ends_with("messages.d.ts")
        )
    );
    let owner = model
        .files
        .iter()
        .find(|file| file.path == "src/App.tsx")
        .expect("page file");
    assert!(owner.imports.iter().any(|path| path == "messages/en.json"));
}

#[test]
fn explicit_locale_is_exact_and_does_not_fall_back() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    shelf(
        root,
        r#"<h1>{labels["shelf.closed"]({}, { locale: "nl" })}</h1>"#,
    );
    let model = extract_page(root);
    let view = root_json(&model);
    assert!(view.contains("De plank is gesloten"), "{view}");
    assert!(!view.contains("The shelf is closed"), "{view}");
    assert!(!view.contains("\"kind\":\"index\""), "{view}");
    assert!(
        !has_diagnostic(&model, "localStorage"),
        "{:?}",
        model.diagnostics
    );
}

#[test]
fn direct_namespace_import_uses_the_declared_output() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    shelf(root, r#"<h1>{labels["shelf.closed"]()}</h1>"#);
    write(
        root,
        "src/App.tsx",
        "import * as labels from \"./generated/messages.js\";\nexport default function Page(){return <h1>{labels[\"shelf.closed\"]()}</h1>;}\n",
    );
    let view = root_json(&extract_page(root));
    assert!(view.contains("The shelf is closed"), "{view}");
    assert!(view.contains("De plank is gesloten"), "{view}");
}

#[test]
fn missing_unknown_parameterized_and_dynamic_calls_stay_unresolved() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    let cases = [
        (
            r#"<h1>{labels["shelf.missing"]()}</h1>"#,
            "Unresolved translation: shelf.missing",
            "The shelf is closed",
        ),
        (
            r#"<h1>{labels["shelf.closed"]({}, { locale: "fr" })}</h1>"#,
            "unknown locale fr",
            "The shelf is closed",
        ),
        (
            r#"<h1>{labels["shelf.closed"]({ locale: "nl" })}</h1>"#,
            "Unresolved translation: shelf.closed",
            "De plank is gesloten",
        ),
        (
            r#"<h1>{labels["shelf.named"]()}</h1>"#,
            "Unresolved translation: shelf.named",
            "Hello {name}",
        ),
        (
            r#"<h1>{labels[name]()}</h1>"#,
            "dynamic key",
            "The shelf is closed",
        ),
        (
            r#"<h1>{labels["shelf.closed"]({}, { locale: "nl", name: "a" })}</h1>"#,
            "Unresolved translation: shelf.closed",
            "De plank is gesloten",
        ),
        (
            r#"<h1>{labels["shelf.closed"]?.()}</h1>"#,
            "optional chain",
            "The shelf is closed",
        ),
        (r#"<h1>{labels.retry()}</h1>"#, "", "Retry"),
    ];
    for (page, diagnostic, absent) in cases {
        shelf(root, page);
        if page.contains("labels[name]") {
            write(
                root,
                "src/App.tsx",
                "import { labels } from \"./labels\";\nexport default function Page(){const name=\"shelf.closed\";return <h1>{labels[name]()}</h1>;}\n",
            );
        }
        let model = extract_page(root);
        let view = root_json(&model);
        assert!(!view.contains(absent), "{page}\n{view}");
        if !diagnostic.is_empty() {
            assert!(
                has_diagnostic(&model, diagnostic),
                "{page} {:?}",
                model.diagnostics
            );
        } else {
            assert!(!has_diagnostic(&model, "localStorage"), "{page}");
        }
    }
}

#[test]
fn wrong_namespace_custom_plugin_and_ambiguous_calls_keep_source() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    let page = r#"<h1>{labels["shelf.closed"]()}</h1>"#;
    shelf(root, page);
    write(
        root,
        "package.json",
        r#"{"scripts":{"compile":"paraglide-js compile --project project.inlang --outdir other/generated --strategy localStorage baseLocale --emit-ts-declarations"}}"#,
    );
    let mismatched = extract_page(root);
    let mismatched_view = root_json(&mismatched);
    assert!(
        mismatched_view.contains("labels[\\\"shelf.closed\\\"]()")
            || mismatched_view.contains("labels[\"shelf.closed\"]()"),
        "{mismatched_view}"
    );
    assert!(
        !mismatched_view.contains("The shelf is closed"),
        "{mismatched_view}"
    );
    assert!(has_diagnostic(&mismatched, "labels"));

    shelf(root, page);
    write(
        root,
        "src/labels.ts",
        "export * as labels from './generated/messages.js';\nexport * as labels from './other/messages.js';\n",
    );
    let ambiguous = extract_page(root);
    let ambiguous_view = root_json(&ambiguous);
    assert!(
        !ambiguous_view.contains("The shelf is closed"),
        "{ambiguous_view}"
    );
    assert!(
        has_diagnostic(&ambiguous, "labels"),
        "{:?}",
        ambiguous.diagnostics
    );

    shelf(root, page);
    write(root, "src/notes.ts", "export const note = \"notes\";\n");
    write(
        root,
        "src/App.tsx",
        "import * as labels from \"./notes\";\nexport default function Page(){return <h1>{labels[\"shelf.closed\"]()}</h1>;}\n",
    );
    let unrelated = root_json(&extract_page(root));
    assert!(!unrelated.contains("The shelf is closed"), "{unrelated}");

    for script in [
        "paraglide-js compile --project project.inlang --outdir src/generated --strategy baseLocale localStorage --emit-ts-declarations",
        "paraglide-js compile --project project.inlang --outdir src/generated --strategy localStorage baseLocale --emit-ts-declarations --watch",
    ] {
        shelf(root, page);
        write(
            root,
            "package.json",
            &format!(r#"{{"scripts":{{"compile":"{script}"}}}}"#),
        );
        let view = root_json(&extract_page(root));
        assert!(!view.contains("The shelf is closed"), "{script}\n{view}");
    }
    shelf(root, page);
    write(
        root,
        "project.inlang/settings.json",
        &settings(
            "https://cdn.jsdelivr.net/npm/@inlang/plugin-message-format@latest/dist/index.js",
            "./messages/{locale}.json",
        ),
    );
    let custom = root_json(&extract_page(root));
    assert!(!custom.contains("The shelf is closed"), "{custom}");
}

#[test]
fn catalog_edits_match_a_fresh_extraction() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    shelf(root, r#"<h1>{labels["shelf.closed"]()}</h1>"#);
    let entry = root.join("src/App.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    write(
        root,
        "messages/en.json",
        r#"{"shelf.closed":"The shelf is shut","shelf.retry":"Retry"}"#,
    );
    let (warm, _) = extract_incremental(root, &entry, &mut cache).expect("warm en");
    let fresh = extract(root, &entry).expect("fresh en");
    assert_eq!(warm, fresh);
    assert_ne!(warm, initial);
    assert!(root_json(&warm).contains("The shelf is shut"));
    write(
        root,
        "messages/nl.json",
        r#"{"shelf.closed":"De kast is dicht","shelf.retry":"Opnieuw"}"#,
    );
    let (warm_nl, _) = extract_incremental(root, &entry, &mut cache).expect("warm nl");
    assert_eq!(warm_nl, extract(root, &entry).expect("fresh nl"));
    assert_ne!(warm_nl, warm);
    assert!(root_json(&warm_nl).contains("De kast is dicht"));
    write(
        root,
        "copy/en.json",
        r#"{"shelf.closed":"Closed copy","shelf.retry":"Retry"}"#,
    );
    write(
        root,
        "copy/nl.json",
        r#"{"shelf.closed":"Gesloten kopie","shelf.retry":"Opnieuw"}"#,
    );
    write(
        root,
        "project.inlang/settings.json",
        &settings(MODULE, "./copy/{locale}.json"),
    );
    let (warm_pattern, _) = extract_incremental(root, &entry, &mut cache).expect("warm pattern");
    assert_eq!(warm_pattern, extract(root, &entry).expect("fresh pattern"));
    assert_ne!(warm_pattern, warm_nl);
    let patterned = root_json(&warm_pattern);
    assert!(patterned.contains("Closed copy"), "{patterned}");
    assert!(!patterned.contains("The shelf is shut"), "{patterned}");
}

#[test]
fn foreign_preview_slot_does_not_supply_the_catalog_locale() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    shelf(root, r#"<h1>{labels["shelf.closed"]()}</h1>"#);
    write(
        root,
        "i18n.json",
        r#"{"$schema":"https://lingo.dev/schema/i18n.json","locale":{"source":"es","targets":["nl"]},"buckets":{"json":{"include":["copy/[locale]/shelf.json"]}}}"#,
    );
    write(root, "copy/es/shelf.json", r#"{"nothing":"Sin libros"}"#);
    write(root, "copy/nl/shelf.json", r#"{"nothing":"Geen boeken"}"#);
    write(
        root,
        "src/App.tsx",
        "import {useTranslation as useCopy} from \"react-i18next\";\nimport {labels} from \"./labels\";\nexport default function Page(){const {t: translate}=useCopy(\"shelf\");return <section><h1>{labels[\"shelf.closed\"]()}</h1><p>{translate(\"nothing\")}</p></section>;}\n",
    );
    let model = extract_page(root);
    let view = root_json(&model);
    assert!(view.contains("Sin libros"), "{view}");
    assert!(!view.contains("The shelf is closed"), "{view}");
    assert!(has_diagnostic(&model, "preview locale is unavailable"));
    let locale = slot(&model);
    let source = locale.source.as_deref().expect("slot source");
    assert!(source.contains("i18n.json#/locale/source"), "{source}");
    assert!(!source.contains("settings.json#/baseLocale"), "{source}");
}

#[test]
fn committed_shelf_fixture_matches_the_declared_catalog() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/paraglide-shelf");
    let model = extract(&root, &root.join("src/App.tsx")).expect("fixture");
    let page = component(&model);
    let view = serde_json::to_string(&page.root).expect("root");
    assert!(view.contains("The shelf is closed"), "{view}");
    assert!(view.contains("Retry"), "{view}");
    assert!(view.contains("De plank is gesloten"), "{view}");
    assert!(view.contains("Opnieuw"), "{view}");
    assert!(!view.contains("Hello {name}"), "{view}");
    let locale = page
        .slots
        .iter()
        .find(|slot| slot.name == "$previewLocale")
        .expect("slot");
    assert!(matches!(&locale.initial, Some(Expr::Literal { value }) if value == "en"));
    assert!(
        model
            .screens
            .iter()
            .any(|screen| screen.component == page.id)
    );
}

fn namespace_alias(root: &Path, name: &str, page: &str) {
    shelf(root, "<h1/>");
    write(
        root,
        "src/labels.ts",
        &format!("export * as {name} from './generated/messages.js';\n"),
    );
    write(
        root,
        "src/App.tsx",
        &format!(
            "import {{ {name} }} from \"./labels\";\nexport default function Page() {{\n  return {page};\n}}\n"
        ),
    );
}

#[test]
fn locale_option_is_the_second_argument() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    namespace_alias(
        root,
        "phrases",
        r#"<h1>{phrases["shelf.closed"]({ locale: "nl" })}</h1>"#,
    );
    assert!(
        !root.join("src/generated/messages.js").exists(),
        "default fixture must not assume generated output"
    );
    let data_field = extract_page(root);
    let data_view = root_json(&data_field);
    assert!(!data_view.contains("De plank is gesloten"), "{data_view}");
    assert!(!data_view.contains("The shelf is closed"), "{data_view}");
    assert!(has_diagnostic(
        &data_field,
        "Unresolved translation: shelf.closed"
    ));

    namespace_alias(
        root,
        "phrases",
        r#"<h1>{phrases["shelf.closed"]({}, { locale: "nl" })}</h1>"#,
    );
    let model = extract_page(root);
    let view = root_json(&model);
    assert!(view.contains("De plank is gesloten"), "{view}");
    assert!(!view.contains("The shelf is closed"), "{view}");
    assert!(!view.contains("\"kind\":\"index\""), "{view}");
    assert!(
        !has_diagnostic(&model, "localStorage"),
        "{:?}",
        model.diagnostics
    );
}

#[test]
fn shadowed_namespace_calls_stay_opaque() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    shelf(root, "<h1/>");
    write(
        root,
        "src/labels.ts",
        "export * as copy from './generated/messages.js';\nexport * as bag from './generated/messages.js';\nexport * as title from './generated/messages.js';\n",
    );
    write(
        root,
        "src/App.tsx",
        r#"import { copy, bag, title } from "./labels";
export default function Page(copy) {
  const bag = null;
  const row = { title: null };
  const { title } = row;
  return <section><h1>{copy["shelf.closed"]()}</h1><p>{bag["shelf.retry"]()}</p><button type="button">{title["shelf.closed"]()}</button></section>;
}
"#,
    );
    assert!(!root.join("src/generated/messages.js").exists());
    let shadowed = root_json(&extract_page(root));
    assert!(!shadowed.contains("The shelf is closed"), "{shadowed}");
    assert!(!shadowed.contains("De plank is gesloten"), "{shadowed}");
    assert!(!shadowed.contains("Retry"), "{shadowed}");
    assert!(!shadowed.contains("Opnieuw"), "{shadowed}");
    assert!(
        shadowed.contains("copy[\\\"shelf.closed\\\"]()")
            || shadowed.contains("copy[\"shelf.closed\"]()"),
        "{shadowed}"
    );
    assert!(
        shadowed.contains("bag[\\\"shelf.retry\\\"]()")
            || shadowed.contains("bag[\"shelf.retry\"]()"),
        "{shadowed}"
    );
    assert!(
        shadowed.contains("title[\\\"shelf.closed\\\"]()")
            || shadowed.contains("title[\"shelf.closed\"]()"),
        "{shadowed}"
    );

    namespace_alias(root, "marks", r#"<h1>{marks["shelf.closed"]()}</h1>"#);
    let open = root_json(&extract_page(root));
    assert!(open.contains("The shelf is closed"), "{open}");
    assert!(open.contains("De plank is gesloten"), "{open}");
}
