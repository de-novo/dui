//! Hooks on the first visit: state, memo and hooks of the project.

use super::{model_text, write};
use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::path::Path;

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
