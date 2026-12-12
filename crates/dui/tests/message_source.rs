//! End-to-end read-only traces against disposable syntax-only maps.
use dui_core::source_model as m;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const APP: &str = r#"import { labels } from "./labels";
import { Other } from "./Other";
export default function Page() {
    return <main><span>{labels["shelf.closed"]()}</span><span>{labels["retry"]()}</span><Other/></main>
}"#;
const NL: &str = r#"{"note":"🌷", "shelf.closed" : "Dicht \"nu\"", "retry":"Opnieuw"}"#;

fn fixture(app: &str, nl: &str) -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path();
    for (path, source) in [
        (
            "package.json",
            r#"{"scripts":{"compile":"paraglide-js compile --project project.inlang --outdir generated --strategy localStorage baseLocale --emit-ts-declarations"}}"#,
        ),
        (
            "project.inlang/settings.json",
            r#"{"baseLocale":"en","locales":["en","nl"],"modules":["https://cdn.jsdelivr.net/npm/@inlang/plugin-message-format@4.0.0/dist/index.js"],"plugin.inlang.messageFormat":{"pathPattern":"messages/{locale}.json"}}"#,
        ),
        (
            "messages/en.json",
            r#"{"shelf.closed":"Closed","retry":"Retry"}"#,
        ),
        ("messages/nl.json", nl),
        (
            "labels.ts",
            "export * as labels from './generated/messages.js';",
        ),
        (
            "Other.tsx",
            r#"import { labels as words } from "./labels";
export function Other() { return <p>{words["shelf.closed"]({}, {locale:"nl"})}</p> }"#,
        ),
        ("App.tsx", app),
        (
            "Unmapped.tsx",
            r#"import {labels} from "./labels"; export function Hidden(){return <p>{labels["retry"]()}</p>}"#,
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, source).expect("fixture");
    }
    temp
}

fn map(root: &Path, index: usize) -> String {
    let model = dui_lang_typescript::extract(root, &root.join("App.tsx")).expect("map");
    fs::write(
        root.join("model.json"),
        serde_json::to_vec(&model).expect("serialize"),
    )
    .expect("save");
    let page = model
        .components
        .iter()
        .find(|c| c.name == "Page")
        .expect("Page");
    page.root.children()[index].children()[0].id().to_owned()
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(root).expect("dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            files.extend(snapshot(&path));
        } else {
            files.insert(path.clone(), fs::read(path).expect("read"));
        }
    }
    files
}

fn trace(root: &Path, node: &str, options: &[&str]) -> Value {
    let before = snapshot(root);
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(root)
        .env("HOME", root)
        .args(["message-source", ".", "model.json", node])
        .args(options)
        .output()
        .expect("trace");
    assert_eq!(before, snapshot(root));
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(report["application"], "blocked", "{report}");
    assert!(report.get("applyToken").is_none());
    report
}

fn unresolved(report: Value) {
    assert_eq!(report["status"], "unresolved", "{report}");
    assert!(report["reason"].is_string());
    for field in ["catalog", "preview", "impact", "call"] {
        assert!(report.get(field).is_none(), "{report}");
    }
}

fn slice<'a>(source: &'a str, evidence: &Value) -> &'a str {
    let loc: m::Location = serde_json::from_value(evidence["location"].clone()).expect("location");
    assert_eq!(evidence["sha256"], format!("{:x}", Sha256::digest(source)));
    &source[loc.start as usize..loc.end as usize]
}

#[test]
fn traces_one_locale_with_distinct_byte_ranges_and_incomplete_impact() {
    let temp = fixture(APP, NL);
    let root = temp.path();
    let id = map(root, 0);
    let report = trace(root, &id, &["--locale", "nl", "--preview", "Gesloten"]);
    println!("{report}");
    assert_eq!(report["status"], "resolved", "{report}");
    assert_eq!(report["catalog"]["location"]["file"], "messages/nl.json");
    assert_eq!(slice(APP, &report["call"]), r#"labels["shelf.closed"]()"#);
    assert_eq!(slice(NL, &report["catalog"]), r#""Dicht \"nu\"""#);
    assert_eq!(
        report["preview"],
        json!({"before":"Dicht \"nu\"","after":"Gesloten"})
    );
    assert_eq!(
        report["blockers"],
        json!(["incomplete-coverage", "known-reuse"])
    );
    let sites = report["impact"]["knownUseSites"].as_array().expect("sites");
    assert_eq!(sites.len(), 2);
    assert_eq!(sites[1]["file"], "Other.tsx");
    let en = trace(root, &id, &["--locale", "en"]);
    assert_eq!(en["catalog"]["value"], "Closed");
    assert!(en.get("preview").is_none());
    assert_eq!(
        en["impact"]["knownUseSites"]
            .as_array()
            .expect("sites")
            .len(),
        1
    );

    let isolated = trace(
        root,
        &map(root, 1),
        &["--locale", "nl", "--preview", "Nogmaals"],
    );
    println!("{isolated}");
    assert_eq!(isolated["impact"]["knownReuse"], false);
    assert_eq!(isolated["impact"]["coverage"], "incomplete");
    assert_eq!(isolated["blockers"], json!(["incomplete-coverage"]));
}

#[test]
fn no_preview_or_impact_without_proof() {
    let options = ["--locale", "nl", "--preview", "New"];
    for nl in [
        r#"{"retry":"Opnieuw"}"#,
        r#"{"shelf.closed":"A","shelf.\u0063losed":"B"}"#,
        r#"{"shelf.closed":"Hallo {name}"}"#,
        r#"{"shelf.closed":42}"#,
    ] {
        let temp = fixture(APP, nl);
        let root = temp.path();
        unresolved(trace(root, &map(root, 0), &options));
    }
    for app in [
        APP.replace("Page()", "Page(labels)"),
        APP.replace(
            "return <main>",
            "if (false) { var labels = other; } return <main>",
        ),
        APP.replace("import { labels }", "import { labels, labels }"),
        APP.replace("import { labels }", "import type { labels }"),
        APP.replace("./labels", "./unknown"),
        APP.replace(r#""shelf.closed""#, "key"),
        APP.replace(r#"]()"#, r#"]({}, {locale:"en"})"#),
        APP.replace(r#"]()"#, r#"]({name:"Ada"})"#),
    ] {
        let temp = fixture(&app, NL);
        let root = temp.path();
        unresolved(trace(root, &map(root, 0), &options));
    }
    let temp = fixture(APP, NL);
    let root = temp.path();
    let id = map(root, 0);
    unresolved(trace(root, &id, &[]));
    unresolved(trace(root, &id, &["--preview", "New"]));
    unresolved(trace(root, &id, &["--locale", "de", "--preview", "New"]));
    unresolved(trace(root, &id, &["--locale", "nl", "--preview", "{name}"]));
    unresolved(trace(root, "unknown", &options));
}

#[test]
fn explicit_call_locale_and_direct_namespace_must_agree() {
    let app = APP
        .replace(
            "import { labels } from \"./labels\"",
            "import * as labels from './generated/messages.js'",
        )
        .replace(r#"]()"#, r#"]({}, {locale:"nl"})"#);
    let temp = fixture(&app, NL);
    let root = temp.path();
    let id = map(root, 0);
    let report = trace(root, &id, &["--locale", "nl"]);
    assert_eq!(report["status"], "resolved", "{report}");
    assert_eq!(report["impact"]["knownReuse"], true);
    unresolved(trace(root, &id, &["--locale", "en", "--preview", "New"]));
}

#[test]
fn changed_or_unrecorded_evidence_cannot_be_used() {
    let temp = fixture(APP, NL);
    let root = temp.path();
    let id = map(root, 0);
    let options = ["--locale", "nl", "--preview", "New"];
    for path in [
        "messages/nl.json",
        "project.inlang/settings.json",
        "package.json",
        "App.tsx",
        "Other.tsx",
        "labels.ts",
    ] {
        let path = root.join(path);
        let original = fs::read_to_string(&path).expect("read");
        fs::write(&path, format!("{original} ")).expect("change");
        unresolved(trace(root, &id, &options));
        fs::write(&path, original).expect("restore");
    }
    let path = root.join("model.json");
    let mut model: m::SourceModel =
        serde_json::from_slice(&fs::read(&path).expect("model")).expect("parse");
    model.files.retain(|f| f.path != "messages/nl.json");
    fs::write(path, serde_json::to_vec(&model).expect("serialize")).expect("write");
    unresolved(trace(root, &id, &options));
}

#[test]
fn workspace_export_requires_current_resolution_and_the_recorded_import_edge() {
    let temp = fixture(&APP.replace("./labels", "@sample/words/labels"), NL);
    let root = temp.path();
    let package = root.join("packages/words");
    fs::create_dir_all(&package).expect("package");
    for file in ["messages", "project.inlang", "labels.ts"] {
        fs::rename(root.join(file), package.join(file)).expect("move into package");
    }
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(root.join("package.json")).expect("read")).expect("json");
    manifest["name"] = json!("@sample/words");
    manifest["exports"] = json!({"./labels":"./labels.ts"});
    fs::write(package.join("package.json"), manifest.to_string()).expect("manifest");
    fs::write(
        root.join("package.json"),
        r#"{"workspaces":["packages/*"],"dependencies":{"@sample/words":"workspace:*"}}"#,
    )
    .expect("workspace");
    fs::write(
        root.join("Other.tsx"),
        "export function Other() { return <p/> }",
    )
    .expect("other");
    let id = map(root, 0);
    let options = ["--locale", "nl", "--preview", "Nieuw"];
    let report = trace(root, &id, &options);
    assert_eq!(report["status"], "resolved", "{report}");
    assert_eq!(
        report["catalog"]["location"]["file"],
        "packages/words/messages/nl.json"
    );
    assert_eq!(report["preview"]["before"], "Dicht \"nu\"");
    let path = root.join("model.json");
    let bytes = fs::read(&path).expect("model");
    let mut model: m::SourceModel = serde_json::from_slice(&bytes).expect("parse");
    let entry = model
        .files
        .iter_mut()
        .find(|f| f.path == "App.tsx")
        .expect("entry");
    assert!(
        entry
            .imports
            .iter()
            .any(|p| p == "packages/words/labels.ts")
    );
    entry.imports.retain(|p| p != "packages/words/labels.ts");
    fs::write(&path, serde_json::to_vec(&model).expect("serialize")).expect("write");
    unresolved(trace(root, &id, &options));
    fs::write(path, bytes).expect("restore");
    let config = root.join("tsconfig.json");
    fs::write(
        &config,
        r#"{"compilerOptions":{"paths":{"@sample/*":["./other/*"]}}}"#,
    )
    .expect("conflicting path alias");
    unresolved(trace(root, &id, &options));
    fs::remove_file(config).expect("remove alias");
    fs::write(
        root.join("package.json"),
        r#"{"workspaces":["packages/*"]}"#,
    )
    .expect("change");
    unresolved(trace(root, &id, &options));
}

#[test]
fn finds_a_message_inside_a_jsx_prop_in_its_declaring_component() {
    let app = r#"import { labels } from "./labels";
function Panel({ footer }: { footer: React.ReactNode }) { return <section>{footer}</section> }
export default function Page() {
    return <Panel footer={<span>{labels["retry"]()}</span>} />
}"#;
    let temp = fixture(app, NL);
    let root = temp.path();
    let model = dui_lang_typescript::extract(root, &root.join("App.tsx")).expect("map");
    let page = model
        .components
        .iter()
        .find(|c| c.name == "Page")
        .expect("Page");
    let m::Node::Instance(panel) = &page.root else {
        panic!("expected panel")
    };
    let m::Expr::NodeValue { node } = &panel.props["footer"] else {
        panic!("expected JSX prop")
    };
    let id = node.children()[0].id();
    let path = root.join("model.json");
    fs::write(&path, serde_json::to_vec(&model).expect("serialize")).expect("save");
    let options = ["--locale", "nl", "--preview", "Nieuw"];
    let report = trace(root, id, &options);
    assert_eq!(report["status"], "resolved", "{report}");
    assert_eq!(report["preview"]["before"], "Opnieuw");
    assert_eq!(slice(app, &report["call"]), r#"labels["retry"]()"#);
    let mut invalid = model.clone();
    invalid.components.push(page.clone());
    fs::write(path, serde_json::to_vec(&invalid).expect("serialize")).expect("save");
    unresolved(trace(root, id, &options));
}
