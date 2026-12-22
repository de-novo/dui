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
fn context_catalog_functions_compile_when_bounded() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "messages.ts",
        r#"
export const TEXTS = {
  en: {
    simple: "ok",
    label: (count) => `${count} total`,
    fixed: (value) => `${value.toFixed(1)}%`,
  },
  alt: {
    simple: "alt",
    label: (count) => `${count} alt`,
    fixed: (value) => `${value.toFixed(1)}%`,
  },
};
"#,
    );
    write(
        dir.path(),
        "locale.tsx",
        r#"
import { createContext, useContext, useState, type ReactNode } from "react";
import { TEXTS } from "./messages";
const LocaleContext = createContext({ locale: "en", t: TEXTS.en });
export function LocaleProvider({children}: {children: ReactNode}) {
  const [locale] = useState("en");
  return <LocaleContext.Provider value={{ locale, t: TEXTS[locale] }}>{children}</LocaleContext.Provider>;
}
export function useText() { return useContext(LocaleContext); }
"#,
    );
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useText } from "./locale";
export default function App() {
  const { t } = useText();
  return <main>{t.label(2)}{t.fixed(4.25)}</main>;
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
    let slot = app
        .slots
        .iter()
        .find(|slot| slot.name == "t")
        .expect("t slot");
    let text = serde_json::to_string(&slot.initial).expect("initial json");
    assert!(text.contains("\"kind\":\"function\""), "{text}");
    assert!(text.contains("\"name\":\"number.toFixed\""), "{text}");
    assert!(!text.contains("(count) =>"), "{text}");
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
    {(2.675).toFixed(2)}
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
        "\"name\":\"number.toFixed\"",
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
fn object_expressions_in_render_preserve_item_and_local_constant_reads() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
type Placed = { screen: { id: string }; frameHeight: number; position: { x: number; y: number } };
export default function App({items, heights, cardWidth}: {items: Placed[]; heights: ReadonlyMap<string, number>; cardWidth: number}) {
  return <main>{items.map((placed) => {
    const height = heights.get(placed.screen.id) ?? placed.frameHeight + 64;
    return <section key={placed.screen.id} style={{
      width: cardWidth,
      height,
      transform: `translate(${placed.position.x}px, ${placed.position.y}px)`,
    }} />;
  })}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let component = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let mut queue = vec![&component.root];
    let mut style = None;
    while let Some(node) = queue.pop() {
        if let m::Node::Element(element) = node
            && element.tag == "section"
        {
            style = element.props.get("style");
        }
        queue.extend(node.children());
    }
    let Some(m::Expr::Object { properties }) = style else {
        panic!(
            "style must remain an evaluative object: {}",
            model_text(&model)
        );
    };
    assert!(properties.contains_key("height"));
    assert!(properties.contains_key("transform"));
    let text = serde_json::to_string(&properties["height"]).expect("height json");
    assert!(text.contains("\"kind\":\"item\""), "{text}");
    assert!(!text.contains("\"kind\":\"opaque\""), "{text}");
    let text = serde_json::to_string(&properties["transform"]).expect("transform json");
    assert!(text.contains("\"kind\":\"item\""), "{text}");
    assert!(!text.contains("\"kind\":\"opaque\""), "{text}");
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
fn pure_math_arrays_and_sorting_compile() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
export default function App({factor}: {factor: number}) {
  return <main>
    {Math.max(2, Math.min(9, 4))}{Math.hypot(3, 4)}
    {[3,1,2].toSorted((a,b) => a - b).join("-")}
    {[1,2,3].reduce((sum,n) => sum + n, 0)}
    {[1,2].flatMap((n) => [n,n]).includes(2)}
    {"abc".at(-1)}{[factor].map((n) => n - 4 * 2).join(",")}{-3}
  </main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    for needle in [
        "\"name\":\"math.max\"",
        "\"name\":\"math.min\"",
        "\"name\":\"math.hypot\"",
        "\"name\":\"toSorted\"",
        "\"name\":\"join\"",
        "\"name\":\"reduce\"",
        "\"name\":\"flatMap\"",
        "\"name\":\"includes\"",
        "\"name\":\"at\"",
        "\"operator\":\"-\"",
        "\"operator\":\"*\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
}

#[test]
fn project_hook_first_visit_uses_state_initial_and_skips_effects() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "hook.ts",
        r#"
import { useEffect, useState } from "react";
export function useFeed(initial: {value: string}, enabled: boolean): {data: {value:string,enabled:boolean}, ready:boolean} {
  const [state, setState] = useState<{value: string, enabled: boolean}>({ value: initial.value, enabled });
  useEffect(() => {
    setState({ value: "polled", enabled });
  }, [enabled]);
  return { data: state, ready: enabled };
}
"#,
    );
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useFeed } from "./hook";
export default function App() {
  const feed = useFeed({ value: "seed" }, true);
  return <main>{feed.data.value}{String(feed.ready)}</main>;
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
    let slot = app
        .slots
        .iter()
        .find(|slot| slot.name == "feed")
        .expect("feed slot");
    let initial = slot.initial.as_ref().expect("first-visit hook initial");
    let text = serde_json::to_string(initial).expect("initial json");
    assert!(text.contains("\"kind\":\"call\""), "{text}");
    assert!(text.contains("\"kind\":\"function\""), "{text}");
    assert!(text.contains("\"value\":\"seed\""), "{text}");
    assert!(!text.contains("polled"), "{text}");
    assert!(!text.contains("\"kind\":\"opaque\""), "{text}");
}

#[test]
fn project_hook_first_visit_compiles_use_memo_guarded_result() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "hook.ts",
        r#"
import { useMemo } from "react";
export function useRender(model: object | undefined) {
  return useMemo(() => {
    if (!model) return undefined;
    return { ready: true };
  }, [model]);
}
"#,
    );
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useRender } from "./hook";
export default function App() {
  const render = useRender(undefined);
  return <main>{render ? "yes" : "no"}</main>;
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
    let slot = app
        .slots
        .iter()
        .find(|slot| slot.name == "render")
        .expect("render slot");
    let initial = serde_json::to_string(&slot.initial).expect("initial json");
    assert!(initial.contains("\"kind\":\"call\""), "{initial}");
    assert!(initial.contains("\"kind\":\"conditional\""), "{initial}");
    assert!(!initial.contains("\"kind\":\"opaque\""), "{initial}");
}

#[test]
fn argumentless_react_state_initializes_to_undefined() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useState } from "react";
export default function App() {
  const [ready, setReady] = useState<boolean>();
  return <main>{ready === undefined ? "empty" : "ready"}</main>;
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
    let ready = app
        .slots
        .iter()
        .find(|slot| slot.name == "ready")
        .expect("ready slot");
    assert!(
        matches!(ready.initial, Some(m::Expr::Undefined)),
        "{ready:#?}"
    );
}

#[test]
fn bounded_query_and_collection_projection_compiles() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "query.ts",
        r#"
type Box = { items: {widths: number[], locale?: string}[], extra: boolean };
export function widthsFor(box: Box): number[] {
  const captured = new Set(box.items.flatMap((item) => item.widths));
  if (box.extra) {
    captured.add(1440);
    captured.add(390);
  }
  return [...captured].sort((a, b) => b - a);
}
export function localesFor(box: Box): string[] {
  return [
    ...new Set(
      box.items.flatMap((item) => [item.locale]).filter((locale): locale is string => typeof locale === "string"),
    ),
  ].sort();
}
export function select(search: string, box: Box) {
  const params = new URLSearchParams(search);
  const widths = widthsFor(box);
  const locales = localesFor(box);
  const rawWidth = params.get("width");
  const parsedWidth = rawWidth !== null ? Number(rawWidth) : NaN;
  const width = Number.isInteger(parsedWidth) && parsedWidth > 0 ? parsedWidth : (widths[0] ?? 0);
  const mode = params.get("mode") ?? "overview";
  let view: string;
  if (mode === "grid") view = "grid";
  else if (rawWidth !== null) view = "details";
  else view = "overview";
  return { width, locales, mode, view };
}
"#,
    );
    write(
        dir.path(),
        "App.tsx",
        r#"
import { select } from "./query";
export default function App({box}: {box: any}) {
  const selection = select("", box);
  const { view, width: chosenWidth } = selection;
  return <main>{view}{chosenWidth}</main>;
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
    let slot = app
        .slots
        .iter()
        .find(|slot| slot.name == "selection")
        .expect("selection slot");
    let initial = slot.initial.as_ref().expect("selection initial");
    let text = serde_json::to_string(initial).expect("initial json");
    for needle in [
        "urlSearchParams",
        "number.isInteger",
        "setAdd",
        "\"name\":\"sort\"",
        "\"name\":\"array\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
    assert!(!text.contains("\"kind\":\"opaque\""), "{text}");
    for (name, path) in [("view", "view"), ("chosenWidth", "width")] {
        let slot = app
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .unwrap_or_else(|| panic!("{name} slot"));
        let initial = serde_json::to_value(slot.initial.as_ref().expect("destructured initial"))
            .expect("initial value");
        assert_eq!(initial["kind"], "slot", "{name}: {initial}");
        assert_eq!(
            initial["path"],
            serde_json::json!([path]),
            "{name}: {initial}"
        );
    }
}

#[test]
fn nested_memo_caches_and_identity_returns_compile_for_destructured_calls() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "view.ts",
        r#"
type Rows = { items: string[] };
type Diff = { rows: Record<string, string> } | null;
const views = new WeakMap<Rows, WeakMap<Diff, Map<string, {diffs: object, visible: Rows}>>>();
const noDiff: Diff = null;
function indexRows(diff: Diff, width: number) {
  if (!diff) return {};
  const out: Record<string, string> = {};
  for (const key of Object.keys(diff.rows)) {
    if (width > 0) out[key] = diff.rows[key];
  }
  return out;
}
function filterRows(rows: Rows, diffs: object, active: boolean, changedOnly: boolean, width: number) {
  if (!active) return rows;
  const items = rows.items.filter((item) => changedOnly && width > 0 && item.length > 0);
  return { ...rows, items };
}
export function viewFor(rows: Rows, diff: Diff, width: number, active: boolean, changedOnly: boolean) {
  let byDiff = views.get(rows);
  if (!byDiff) views.set(rows, (byDiff = new WeakMap()));
  let byOptions = byDiff.get(diff ?? noDiff);
  if (!byOptions) byDiff.set(diff ?? noDiff, (byOptions = new Map()));
  const key = `${width}|${active}|${changedOnly}`;
  let view = byOptions.get(key);
  if (!view) {
    const diffs = indexRows(diff, width);
    view = { diffs, visible: filterRows(rows, diffs, active, changedOnly, width) };
    byOptions.set(key, view);
  }
  return view;
}
"#,
    );
    write(
        dir.path(),
        "App.tsx",
        r#"
import { viewFor } from "./view";
export default function App({rows, width, active, changedOnly}: {rows: any; width: number; active: boolean; changedOnly: boolean}) {
  const { visible, diffs } = viewFor(rows, null, width, active, changedOnly);
  return <main>{visible}{diffs}</main>;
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
    for name in ["visible", "diffs"] {
        let slot = app
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .unwrap_or_else(|| panic!("{name} slot"));
        let initial = serde_json::to_value(slot.initial.as_ref().expect("destructured initial"))
            .expect("initial json");
        assert_eq!(initial["kind"], "index", "{name}: {initial}");
        let text = serde_json::to_string(&initial).expect("initial text");
        assert!(!text.contains("viewFor"), "{name}: {text}");
        assert!(text.contains("\"kind\":\"conditional\""), "{name}: {text}");
    }
}

#[test]
fn zero_argument_state_initializers_keep_exact_host_expression_reads() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useState } from "react";
export default function App() {
  const [compare] = useState(() => {
    const fromUrl = new URLSearchParams(location.search).get("compare");
    return fromUrl ?? "";
  });
  const pair = compare ? `${compare}::current` : "";
  return <main>{pair}</main>;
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
    let compare = app
        .slots
        .iter()
        .find(|slot| slot.name == "compare")
        .expect("compare slot");
    let text = serde_json::to_string(compare.initial.as_ref().expect("compare initial"))
        .expect("initial json");
    assert!(text.contains("location.search"), "{text}");
    assert!(text.contains("\"name\":\"get\""), "{text}");
    let pair = app
        .slots
        .iter()
        .find(|slot| slot.name == "pair")
        .expect("pair slot");
    let pair_text = serde_json::to_string(pair.initial.as_ref().expect("pair initial"))
        .expect("pair initial json");
    assert!(
        pair_text.contains("\"kind\":\"conditional\""),
        "{pair_text}"
    );
}

#[test]
fn use_memo_block_bodies_compile_only_when_every_statement_is_pure() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useMemo, useState } from "react";
export default function App({rows}: {rows: {key:string, tags:string[]}[]}) {
  const [enabled] = useState(true);
  const labels = useMemo(() => {
    const allowed = new Set(["a", "b"]);
    const finite = Number.isFinite(rows.length);
    if (!enabled || !finite || !Array.isArray(rows)) return [];
    return rows.filter((row) => allowed.has(row.key)).map((row) => row.key);
  }, [rows, enabled]);
  return <main>{labels.join(",")}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    for needle in [
        "\"name\":\"setHas\"",
        "\"name\":\"array.isArray\"",
        "\"name\":\"number.isFinite\"",
        "\"kind\":\"conditional\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let labels = app
        .slots
        .iter()
        .find(|slot| slot.name == "labels")
        .expect("labels");
    assert!(matches!(labels.initial, Some(m::Expr::Call { .. })));
}

#[test]
fn pure_maps_infinity_and_leading_object_spread_compile() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
function merged() {
  const base = { a: 1, nested: { ok: true } };
  return { ...base, b: 2 };
}
export default function App() {
  const empty = new Map();
  return <main>
    {new Map([["a", 1]]).get("a")}{empty.has("a")}{Infinity}{merged().b}
  </main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    for needle in [
        "\"name\":\"map.create\"",
        "\"name\":\"get\"",
        "\"name\":\"setHas\"",
        "\"name\":\"infinity\"",
        "\"kind\":\"record\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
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
fn immutable_local_chains_compile_inside_render_callbacks() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
export default function App({items, imageUrl}: {items: {cells: {image?: string}[]}[]; imageUrl: (name: string) => string}) {
  return <main>{items.map((row) => {
    const cell = row.cells[0];
    const direct = cell?.image ? imageUrl(cell.image) : undefined;
    const src = direct;
    return <img key={cell?.image} src={src} alt="" />;
  })}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    assert!(
        !text.contains("\"src\":{\"kind\":\"opaque\""),
        "callback-local chained src must not be opaque: {text}"
    );
    assert!(
        text.contains("\"kind\":\"optionalIndex\""),
        "optional cell read should remain in the lowered expression: {text}"
    );
}

#[test]
fn immutable_local_chains_compile_project_helper_calls() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
type Cell = {width: number; image?: string};
type Screen = {cells: Cell[]};
function preferredCellForWidth(screen: Screen, width?: number) {
  if (width !== undefined) {
    const exact = screen.cells.find((c) => c.width === width && c.image);
    if (exact) return exact;
  }
  return screen.cells.find((c) => c.image) ?? screen.cells[0];
}
function resolveUrl(mode: string, diff: object | undefined, before: string | undefined, after: string, fallback: string | undefined) {
  if (!diff) return fallback;
  return `${before}/${after}/${mode}`;
}
export default function App({items, width, diffActive, diffsByPath, diffVisualMode, beforeRunKey, afterRunKey, imageUrl}: {items: Screen[]; width?: number; diffActive: boolean; diffsByPath: Record<string, object>; diffVisualMode: string; beforeRunKey?: string; afterRunKey: string; imageUrl: (name: string) => string}) {
  return <main>{items.map((screen) => {
    const cell = preferredCellForWidth(screen, width);
    const screenDiff = diffActive ? diffsByPath[screen.path] : undefined;
    const fallbackSrc = cell?.image ? imageUrl(cell.image) : undefined;
    const src = screenDiff
      ? resolveUrl(diffVisualMode, screenDiff, beforeRunKey, afterRunKey, fallbackSrc)
      : fallbackSrc;
    return <img key={cell?.image} src={src} alt="" />;
  })}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    assert!(
        !text.contains("\"src\":{\"kind\":\"opaque\""),
        "callback-local chained src must not be opaque: {text}"
    );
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

#[test]
fn local_mutation_programs_compile_for_layout_like_grid() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
type Item = { id: string; width: number };
function grid(items: Item[], measured: ReadonlyMap<string, number> = new Map()) {
  const heights = new Map(items.map((item) => [item.id, measured.get(item.id) ?? item.width]));
  const children = new Map<string, string[]>();
  const seen = new Set<string>();
  const queue = [{ id: items[0].id }];
  const forest: string[] = [];
  for (const item of queue) {
    if (seen.has(item.id)) continue;
    seen.add(item.id);
    children.set(item.id, []);
    for (const next of items) {
      if (next.id === item.id || seen.has(next.id)) continue;
      seen.add(next.id);
      forest.push(next.id);
      children.get(item.id)!.push(next.id);
      queue.push({ id: next.id });
    }
  }
  const positions = new Map<string, { x: number; y: number }>();
  for (const { id } of [...queue].reverse()) {
    const branches = children.get(id)!;
    const width = branches.reduce((sum, child) => sum + (heights.get(child) ?? 0), 0);
    positions.set(id, { x: width, y: (heights.get(id) ?? 0) + width });
  }
  const nodes = queue.map(({ id }) => {
    const position = positions.get(id)!;
    for (const child of children.get(id)!) {
      const local = positions.get(child)!;
      positions.set(child, { x: position.x + local.x, y: position.y + local.y });
    }
    return { id, position };
  });
  let x = 0, y = 0;
  for (const node of nodes) {
    x += node.position.x;
    y += node.position.y;
  }
  return { nodes, x, y, total: items.length };
}
export default function App({items}: {items: Item[]}) {
  return <main>{grid(items, new Map()).total}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    for needle in [
        "\"kind\":\"program\"",
        "\"kind\":\"forOf\"",
        "\"kind\":\"push\"",
        "\"kind\":\"setAdd\"",
        "\"kind\":\"mapSet\"",
        "\"kind\":\"array\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
    assert!(!text.contains("grid(items"), "{text}");
}

#[test]
fn bounded_programs_cover_classic_loops_switch_url_and_render_scope_destructuring() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useMemo } from "react";
function routePath(port: string, raw: string) {
  let out = "";
  for (let i = 0; i < 2; i += 1) {
    out += `${i}`;
  }
  switch (port) {
    case "left":
      out += "L";
      break;
    default:
      out += "R";
      break;
  }
  try {
    const url = new URL(raw, "https://example.test/base/");
    out += url.pathname;
  } catch {
    out += "bad";
  }
  return `${out}:${JSON.stringify([raw])}`;
}
export default function App() {
  const layout = useMemo(() => ({ metrics: { column: 320, row: 420 } }), []);
  const { column, row } = layout.metrics;
  const value = useMemo(() => routePath("left", `/cards/${column + row}`), [column, row]);
  return <main>{value}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let text = model_text(&model);
    for needle in [
        "\"kind\":\"program\"",
        "\"kind\":\"for\"",
        "\"name\":\"url.create\"",
        "\"name\":\"json.stringify\"",
    ] {
        assert!(text.contains(needle), "missing {needle}: {text}");
    }
    let slot = model.components[0]
        .slots
        .iter()
        .find(|slot| slot.name == "value")
        .expect("value slot");
    let initial = serde_json::to_string(&slot.initial).expect("initial json");
    assert!(!initial.contains("\"kind\":\"opaque\""), "{initial}");
}

#[test]
fn empty_map_state_initializer_compiles_in_render_scope() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useState } from "react";
import { Map as MapIcon } from "lucide-react";
export default function App() {
  const [heights, setHeights] = useState<ReadonlyMap<string, number>>(() => new Map());
  return <main>{heights.size}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let slot = model.components[0]
        .slots
        .iter()
        .find(|slot| slot.name == "heights")
        .expect("heights slot");
    let text = serde_json::to_string(&slot.initial).expect("json");
    assert!(text.contains("\"name\":\"map.create\""), "{text}");
    assert!(!text.contains("\"kind\":\"opaque\""), "{text}");
}

#[test]
fn regexp_quantifiers_with_exact_bounds_follow_character_classes() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
export default function App({code}: {code: string}) {
  const valid = /^[A-Z]{2}[0-9]{1,3}$/.test(code);
  const malformed = /^[A-Z]{x}$/.test(code);
  return <main data-valid={valid} data-malformed={malformed} />;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let initial = |name: &str| {
        let slot = model.components[0]
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .expect("slot");
        serde_json::to_string(&slot.initial).expect("json")
    };
    assert!(
        initial("valid").contains("\"name\":\"regexTest\""),
        "{}",
        initial("valid")
    );
    assert!(
        !initial("malformed").contains("\"name\":\"regexTest\""),
        "{}",
        initial("malformed")
    );
}

#[test]
fn own_property_checks_need_the_global_object() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "global.tsx",
        r#"
const entries = { ready: 1 };
export default function App({name}: {name: string}) {
  const known = Object.prototype.hasOwnProperty.call(entries, name);
  return <main data-known={known} />;
}
"#,
    );
    write(
        dir.path(),
        "shadowed.tsx",
        r#"
import { Object } from "./registry";
const entries = { ready: 1 };
export default function App({name}: {name: string}) {
  const known = Object.prototype.hasOwnProperty.call(entries, name);
  return <main data-known={known} />;
}
"#,
    );
    for (entry, is_global) in [("global.tsx", true), ("shadowed.tsx", false)] {
        let model = extract(dir.path(), Path::new(entry)).expect("extract");
        let text = model_text(&model);
        assert_eq!(
            text.contains("\"name\":\"objectHas\""),
            is_global,
            "{entry}: {text}"
        );
    }
}

#[test]
fn a_switch_with_only_a_default_clause_keeps_every_statement() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useMemo } from "react";
function label(kind: string) {
  let out = "";
  switch (kind) {
    default:
      out += "first";
      out += "second";
      break;
  }
  return out;
}
export default function App() {
  const text = useMemo(() => label("any"), []);
  return <main>{text}</main>;
}
"#,
    );
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let slot = model.components[0]
        .slots
        .iter()
        .find(|slot| slot.name == "text")
        .expect("text slot");
    let initial = serde_json::to_string(&slot.initial).expect("json");
    assert!(initial.contains("\"kind\":\"program\""), "{initial}");
    assert!(initial.contains("\"first\""), "{initial}");
    assert!(initial.contains("\"second\""), "{initial}");
}
