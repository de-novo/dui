use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::{fs, path::Path};

fn write(dir: &Path, rel: &str, text: &str) {
    if let Some(parent) = dir.join(rel).parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(dir.join(rel), text).expect("write");
}

fn model_text(model: &m::SourceModel) -> String {
    serde_json::to_string(model).expect("json")
}

#[test]
fn pure_project_functions_compile_across_files_with_closures_memo_and_builtins() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "parts.ts",
        r#"
export function joinParts(left: string, right: string) {
  const clean = left.trim();
  return `${clean}/${right}`;
}
"#,
    );
    write(
        dir.path(),
        "helpers.ts",
        r#"
import { joinParts } from "./parts";
const dash = "-";
export function closure(prefix: string) {
  return (value: string) => `${prefix}${dash}${value}`;
}
export function label(row: {key: string}, suffix: string) {
  return joinParts(row.key, suffix);
}
const closures = new WeakMap<object, (part: string) => string>();
export function memoClosure(row: {key: string}) {
  let found = closures.get(row);
  if (!found) {
    found = (part: string) => `${row.key}:${part}`;
    closures.set(row, found);
  }
  return found;
}
"#,
    );
    write(
        dir.path(),
        "App.tsx",
        r#"
import { closure, label, memoClosure } from "./helpers";
function localTag(name: string) { return `<${name}>`; }
export default function App({row}: {row: {key: string}}) {
  return <main>
    {label(row, "x")}
    {localTag(row.key)}
    {closure("pre")("v")}
    {memoClosure(row)("p")}
    {encodeURIComponent(row.key)}
    {row.key.replace("a", "b")}
    {row.key.slice(1)}
    {[1,2,3].filter((n) => n > 1).map((n) => String(n))}
    {Boolean([1,2,3].map((n) => n).find((n) => n === 2))}
    {[1,2,3].some((n) => n === 2)}{[1,2,3].every((n) => n > 0)}
  </main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    for needle in [
        "\"kind\":\"function\"",
        "\"kind\":\"call\"",
        "\"kind\":\"builtin\"",
        "\"name\":\"encodeURIComponent\"",
        "\"name\":\"replace\"",
        "\"name\":\"filter\"",
        "\"name\":\"map\"",
        "\"name\":\"some\"",
        "\"name\":\"every\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
    assert!(!text.contains("memoClosure(row)"), "{text}");
    assert!(!text.contains("joinParts(row.key,suffix)"), "{text}");
}

#[test]
fn module_constants_object_parameters_and_recursion_are_bounded() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "lib.ts",
        r#"
export const table = { suffix: "end", sep: ":" };
export function describe({key}: {key: string}) {
  return `${key}${table.sep}${table.suffix}`;
}
export function joinAll(items: string[]): string {
  if (items.length === 0) return "";
  return items[0] + joinAll(items.slice(1));
}
"#,
    );
    write(
        dir.path(),
        "App.tsx",
        r#"
import { describe, joinAll } from "./lib";
export default function App({row}: {row: {key: string}}) {
  return <main>{describe(row)}{joinAll(["a","b"])}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    assert!(text.contains("\"kind\":\"object\""), "{text}");
    assert!(text.contains("\"kind\":\"function\""), "{text}");
    assert!(text.contains("\"kind\":\"function\""), "{text}");
    assert!(text.contains("joinAll(items.slice(1))"), "{text}");
}

#[test]
fn impure_mutation_and_unsupported_builtins_stay_opaque() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
function clock(prefix: string) { return `${Date.now()}:${prefix}`; }
function mutation(value: string) { const out = { value }; out.value = "changed"; return out.value; }
function unsupported(value: string) { return value.normalize("NFC"); }
function missing() { return Date.now(); }
function identity(value: string, extra: number) { return value; }
export default function App({name}: {name: string}) {
  return <main>{clock(name)}{mutation(name)}{unsupported(name)}{identity(name, missing())}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let text = serde_json::to_string(&app.root).expect("root");
    assert!(text.contains("clock(name)"), "{text}");
    assert!(text.contains("mutation(name)"), "{text}");
    assert!(text.contains("unsupported(name)"), "{text}");
    assert!(text.contains("identity(name, missing())"), "{text}");
    assert!(!text.contains("\"name\":\"normalize\""), "{text}");
}

#[test]
fn inlined_local_initializers_keep_callback_parameters_out_of_outer_reads() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
export default function App({items}: {items: {id: string}[]}) {
  const ids = items.map((item) => item.id);
  const label = (value: string) => value.trim();
  return <button onClick={() => { console.log(ids, label("x")); }}>open</button>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(button) = &app.root else {
        panic!("button root: {:?}", app.root);
    };
    let Some(m::Expr::Opaque { reads, .. }) = button.props.get("onClick") else {
        panic!("opaque click handler: {:?}", button.props);
    };
    assert!(
        reads
            .iter()
            .any(|read| matches!(read, m::Expr::Slot { .. })),
        "the outer items read must remain evidence: {reads:#?}"
    );
    for escaped in ["item", "value"] {
        assert!(
            !reads
                .iter()
                .any(|read| matches!(read, m::Expr::Binding { name, .. } if name == escaped)),
            "callback parameter {escaped} escaped into the outer reads: {reads:#?}"
        );
    }
}

#[test]
fn regexp_test_uses_the_bounded_regular_only_subset() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
export default function App({className}: {className?: string}) {
  const wide = /(^|\s)w-auto(\s|$)/.test(className ?? "");
  const grouped = /^(?:sm|md)-[a-z]+$/.test(className ?? "");
  const unsupported = /(?=x)x/.test(className ?? "");
  return <main data-inline={/(^|\s)w-auto(\s|$)/.test(className ?? "")} data-wide={wide} data-grouped={grouped}>{unsupported ? "yes" : "no"}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    assert_eq!(text.matches("\"name\":\"regexTest\"").count(), 5, "{text}");
    assert!(
        text.contains("(?=x)x"),
        "unsupported regexp must stay opaque: {text}"
    );
    assert!(
        !text.contains("\\\"name\\\":\\\"regexTest\\\".*(?=x)x"),
        "{text}"
    );
}
