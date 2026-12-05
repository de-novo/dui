use dui_core::source_model::{self as m, Expr, Match, Node};
use std::path::Path;

fn extract(source: &str, extra: &[(&str, &str)]) -> m::SourceModel {
    let fixture = tempfile::tempdir().expect("fixture");
    std::fs::write(fixture.path().join("App.tsx"), source).expect("write app");
    for (path, text) in extra {
        if let Some(parent) = fixture.path().join(path).parent() {
            std::fs::create_dir_all(parent).expect("dir");
        }
        std::fs::write(fixture.path().join(path), text).expect("write extra");
    }
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    model
}

fn component<'a>(model: &'a m::SourceModel, name: &str) -> &'a m::Component {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("missing component {name}"))
}

fn walk<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
    out.push(node);
    for child in node.children() {
        walk(child, out);
    }
    if let Node::Branch(branch) = node {
        for arm in &branch.arms {
            for child in &arm.children {
                walk(child, out);
            }
        }
    }
}

#[test]
fn map_templates_accept_destructured_items_and_an_index_parameter() {
    let model = extract(
        r#"
type Rect = { x: number; y: number; width: number; height: number };
type Guide = { vertical: boolean; position: number };
export default function App({ lines }: { lines: Guide[] }) {
  return <svg>{lines.map(({ vertical, position: value }, index) => {
    return <line key={index} x1={vertical ? value : 0} x2={vertical ? value : 100} />;
  })}</svg>;
}
"#,
        &[],
    );
    let mut nodes = Vec::new();
    walk(&component(&model, "App").root, &mut nodes);
    let list = nodes
        .iter()
        .find_map(|node| match node {
            Node::List(list) => Some(list),
            _ => None,
        })
        .expect("recovered list");
    let Node::Element(line) = &list.children[0] else {
        panic!("line template")
    };
    let Expr::Conditional { condition, .. } = &line.props["x1"] else {
        panic!("conditional x1")
    };
    assert!(matches!(condition.as_ref(), Expr::Item { path, .. } if path == &["vertical"]));
    assert!(
        !nodes
            .iter()
            .any(|node| matches!(node, Node::Placeholder(_)))
    );
}

#[test]
fn typed_record_spread_flattens_declared_intrinsic_fields() {
    let model = extract(
        r#"
type Rect = { x: number; y: number; width: number; height: number };
type Row = { rect: Rect };
type Focus = { first: Row };
export default function App({ rows, focus }: { rows: Row[]; focus?: Focus }) {
  return <svg>{rows.map((row, index) => <rect key={index} {...row.rect} />)}<rect {...focus.first.rect} /></svg>;
}
"#,
        &[],
    );
    let mut nodes = Vec::new();
    walk(&component(&model, "App").root, &mut nodes);
    let rect = nodes
        .iter()
        .find_map(|node| match node {
            Node::Element(element) if element.tag == "rect" => Some(element),
            _ => None,
        })
        .expect("rect element");
    assert_eq!(rect.prop_sources.len(), 1);
    let Expr::Object { properties } = &rect.prop_sources[0] else {
        panic!("typed spread record")
    };
    for key in ["x", "y", "width", "height"] {
        assert!(
            matches!(&properties[key], Expr::Item { path, .. } if path == &["rect", key]),
            "missing typed spread field {key}"
        );
    }
    let focus_rect = nodes
        .iter()
        .filter_map(|node| match node {
            Node::Element(element) if element.tag == "rect" => Some(element),
            _ => None,
        })
        .nth(1)
        .expect("focus rect element");
    let Expr::Object {
        properties: focus_props,
    } = &focus_rect.prop_sources[0]
    else {
        panic!("focus spread record")
    };
    assert!(matches!(
        &focus_props["x"],
        Expr::Slot { path, .. } if path == &["first", "rect", "x"]
    ));
    assert!(
        !nodes
            .iter()
            .any(|node| matches!(node, Node::Placeholder(_)))
    );
}

#[test]
fn lazy_dynamic_imports_resolve_to_their_exported_component() {
    let model = extract(
        r#"
import { lazy } from "react";
const Panel = lazy(() => import("./Panel").then((m) => ({ default: m.Panel })));
export default function App() {
  return <main><Panel /></main>;
}
"#,
        &[(
            "Panel.tsx",
            "export function Panel() { return <section>panel</section> }",
        )],
    );
    let mut nodes = Vec::new();
    walk(&component(&model, "App").root, &mut nodes);
    assert!(
        nodes.iter().any(|node| matches!(
            node,
            Node::Instance(instance) if instance.component == "Panel.tsx#Panel"
        )),
        "root {:?}, components {:?}, diagnostics {:?}",
        component(&model, "App").root,
        model
            .components
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        model.diagnostics
    );
    assert!(
        !nodes
            .iter()
            .any(|node| matches!(node, Node::Placeholder(_)))
    );
}

#[test]
fn local_component_choices_become_closed_branches() {
    let model = extract(
        r#"
import { Moon, Sun, Monitor } from "icons";
export default function App({ dark, theme }: { dark: boolean; theme: string }) {
  const Binary = dark ? Moon : Sun;
  const Themed = { dark: Moon, light: Sun, system: Monitor }[theme];
  return <div><Binary aria-hidden="true" /><Themed aria-hidden="true" /></div>;
}
"#,
        &[],
    );
    let mut nodes = Vec::new();
    walk(&component(&model, "App").root, &mut nodes);
    let branches = nodes
        .iter()
        .filter_map(|node| match node {
            Node::Branch(branch) => Some(branch),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(branches.iter().any(|branch| {
        branch.arms.len() == 2
            && branch
                .arms
                .iter()
                .any(|arm| matches!(arm.when, Match::Truthy(true)))
    }));
    assert!(branches.iter().any(|branch| {
        branch
            .arms
            .iter()
            .any(|arm| matches!(arm.when, Match::Equals(ref value) if value == "dark"))
            && branch
                .arms
                .iter()
                .any(|arm| matches!(arm.when, Match::Equals(ref value) if value == "light"))
            && branch
                .arms
                .iter()
                .any(|arm| matches!(arm.when, Match::Otherwise))
    }));
    assert!(
        !nodes
            .iter()
            .any(|node| matches!(node, Node::Placeholder(_)))
    );
}

#[test]
fn context_hook_catalog_preserves_locale_object_provenance() {
    let model = extract(
        r#"
import { useI18n } from "./LocaleContext";
export default function App() {
  const { locale, t } = useI18n();
  return <h1 data-locale={locale}>{t.title}</h1>;
}
"#,
        &[
            (
                "messages.ts",
                r#"export const MESSAGES = {
  en: { title: "English title", nested: { close: "Close" }, count: (n: number) => `${n}` },
  ko: { title: "한국어 제목", nested: { close: "닫기" }, count: (n: number) => `${n}` },
};"#,
            ),
            (
                "LocaleContext.tsx",
                r#"import { createContext, useContext, useState, type ReactNode } from "react";
import { MESSAGES } from "./messages";
const LocaleContext = createContext({ locale: "en", setLocale: (_: string) => {}, t: MESSAGES.en });
export function LocaleProvider({ children }: { children: ReactNode }) {
  const [locale, setLocale] = useState("en");
  return <LocaleContext.Provider value={{ locale, setLocale, t: MESSAGES[locale] }}>{children}</LocaleContext.Provider>;
}
export function useI18n() {
  return useContext(LocaleContext);
}
"#,
            ),
        ],
    );
    let slot = component(&model, "App")
        .slots
        .iter()
        .find(|slot| slot.name == "t")
        .expect("t slot");
    let Some(Expr::Index { object, key }) = &slot.initial else {
        panic!("locale catalog index")
    };
    assert!(matches!(key.as_ref(), Expr::Slot { slot, .. } if slot.ends_with(".locale")));
    let Expr::Object { properties } = object.as_ref() else {
        panic!("catalog object")
    };
    for locale in ["en", "ko"] {
        assert!(properties.contains_key(locale), "missing locale {locale}");
    }
}

#[test]
fn row_dependent_json_is_linked_only_without_application_transforms() {
    let fixture = tempfile::tempdir().expect("fixture");
    std::fs::create_dir_all(fixture.path().join("data/a")).expect("data dir");
    std::fs::write(
        fixture.path().join("data/rows.json"),
        r#"[{"key":"a","project":"Example"}]"#,
    )
    .expect("rows");
    std::fs::write(
        fixture.path().join("data/a/item.json"),
        r#"{"project":"Example","answer":42}"#,
    )
    .expect("item");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
type Row = { key: string; project: string };
async function json(url: string) {
  const response = await fetch(url);
  return response.json();
}
declare function transform(value: unknown): unknown;
function Viewer({ initialRuns, run, payload, transformed }: { initialRuns: Row[]; run?: Row; payload?: any; transformed?: unknown }) {
  return <main>{run?.project}{initialRuns.length}{String(payload)}{String(transformed)}</main>;
}
const rows = await json("/data/rows.json");
const key = new URLSearchParams(location.search).get("run");
const run = key === null ? rows[0] : rows.find((row) => row.key === key);
function itemUrl(file: string, row: Row) { return `/data/${row.key}/${file}`; }
const payload = run ? await json(itemUrl("item.json", run)) : undefined;
const transformed = run ? transform(await json(itemUrl("item.json", run))) : undefined;
document.getElementById("root").render(<Viewer initialRuns={rows} run={run} payload={payload} transformed={transformed} />);
"#,
    )
    .expect("app");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid row json model");
    let viewer = component(&model, "Viewer");
    let payload = viewer
        .slots
        .iter()
        .find(|slot| slot.name == "payload")
        .expect("payload slot");
    let Some(Expr::Conditional { consequent, .. }) = &payload.initial else {
        panic!(
            "payload conditional: slot {:?}, diagnostics {:?}",
            payload.initial, model.diagnostics
        )
    };
    let Expr::Index { object, .. } = consequent.as_ref() else {
        panic!("indexed payload")
    };
    let Expr::Entries { source } = object.as_ref() else {
        panic!("payload entries")
    };
    let text = serde_json::to_string(source).expect("serialize entries");
    assert!(
        text.contains("\"answer\":42"),
        "raw row json missing: {text}"
    );
    assert!(
        model
            .files
            .iter()
            .any(|file| file.path == "data/a/item.json"),
        "row json must be an indexed source file"
    );
    let transformed = viewer
        .slots
        .iter()
        .find(|slot| slot.name == "transformed")
        .expect("transformed slot");
    assert!(
        transformed.initial.is_none(),
        "application transforms stay unresolved: {:?}",
        transformed.initial
    );
}

#[test]
fn initial_url_query_comparisons_use_nullable_query_inputs() {
    let model = extract(
        r#"
import { useState } from "react";
export default function App() {
  const [search] = useState(location.search);
  const params = new URLSearchParams(search);
  const isDiff = params.get("view") === "diff";
  return <main>{isDiff ? <span>diff</span> : <span>map</span>}</main>;
}
"#,
        &[],
    );
    let app = component(&model, "App");
    let query = app
        .slots
        .iter()
        .find(|slot| slot.name == "search.view")
        .expect("view query slot");
    assert_eq!(query.kind, m::SlotKind::Query);
    assert!(matches!(
        query.initial,
        Some(Expr::Literal {
            value: serde_json::Value::Null
        })
    ));
    let gate = app
        .slots
        .iter()
        .find(|slot| slot.name == "isDiff")
        .expect("gate slot");
    assert!(matches!(
        gate.initial,
        Some(Expr::Binary { ref operator, .. }) if operator == "==="
    ));
}
