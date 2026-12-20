//! Literal initial `useState` media queries. The fixture breakpoint is 720px,
//! distinct from the demo picker's 768px.
use dui_core::source_model::{self as m, Expr, Length, LengthUnit, Node, TypeRef};
use dui_lang_typescript::extract;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

fn component<'a>(model: &'a m::SourceModel, name: &str) -> &'a m::Component {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn slot<'a>(component: &'a m::Component, name: &str) -> &'a m::Slot {
    component
        .slots
        .iter()
        .find(|slot| slot.name == name)
        .unwrap_or_else(|| panic!("missing slot {name}"))
}

fn px(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Px,
    }
}

/// Same inclusive comparison the model renderer uses: a bound fails only when the
/// logical width is strictly outside it.
fn includes(expr: &Expr, width: f64) -> bool {
    let Expr::ViewportMatches {
        min_width,
        max_width,
    } = expr
    else {
        panic!("expected a viewport query, got {expr:?}");
    };
    if let Some(min) = min_width {
        assert_eq!(min.unit, LengthUnit::Px);
        if width < min.value {
            return false;
        }
    }
    if let Some(max) = max_width {
        assert_eq!(max.unit, LengthUnit::Px);
        if width > max.value {
            return false;
        }
    }
    true
}

/// Seed slot initials in source order, the same way the canvas renderer does, for the
/// expressions this lowering produces. An unknown form stays unset.
fn seeded(component: &m::Component, width: f64) -> BTreeMap<String, Value> {
    let mut known = BTreeMap::new();
    for slot in &component.slots {
        let Some(initial) = &slot.initial else {
            continue;
        };
        if let Some(value) = eval_initial(initial, &known, width) {
            known.insert(slot.id.clone(), value);
        }
    }
    known
}

fn eval_initial(expr: &Expr, known: &BTreeMap<String, Value>, width: f64) -> Option<Value> {
    match expr {
        Expr::ViewportMatches { .. } => Some(Value::Bool(includes(expr, width))),
        Expr::Literal { value } => Some(value.clone()),
        Expr::Slot { slot, path } if path.is_empty() => known.get(slot).cloned(),
        Expr::Binary {
            operator,
            left,
            right,
        } if operator == "&&" => {
            let left = eval_initial(left, known, width)?;
            if !js_bool(&left) {
                return Some(left);
            }
            eval_initial(right, known, width)
        }
        Expr::Binary {
            operator,
            left,
            right,
        } if operator == "===" => {
            let left = eval_initial(left, known, width)?;
            let right = eval_initial(right, known, width)?;
            Some(Value::Bool(left == right))
        }
        _ => None,
    }
}

fn js_bool(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|value| value != 0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn selected_arm<'a>(branch: &'a m::Branch, value: &Value) -> &'a m::Arm {
    branch
        .arms
        .iter()
        .find(|arm| match &arm.when {
            m::Match::Otherwise => true,
            m::Match::Truthy(flag) => js_bool(value) == *flag,
            m::Match::Equals(expected) => expected == value,
        })
        .expect("branch arm")
}

fn component_names(nodes: &[Node], out: &mut Vec<String>) {
    for node in nodes {
        match node {
            Node::Instance(node) => out.push(node.component.clone()),
            Node::Element(node) => {
                out.push(node.tag.clone());
                component_names(&node.children, out);
            }
            Node::Fragment(node) => component_names(&node.children, out),
            Node::Layer(node) => component_names(&node.children, out),
            Node::CreateElement(node) => component_names(&node.children, out),
            Node::Text(_)
            | Node::Branch(_)
            | Node::List(_)
            | Node::Outlet(_)
            | Node::Invoke(_)
            | Node::RenderFunction(_)
            | Node::Placeholder(_) => {}
        }
    }
}

fn literal_text(node: &Node) -> String {
    let mut out = String::new();
    collect_text(node, &mut out);
    out
}

fn collect_text(node: &Node, out: &mut String) {
    match node {
        Node::Fragment(node) => {
            for child in &node.children {
                collect_text(child, out);
            }
        }
        Node::Element(node) => {
            for child in &node.children {
                collect_text(child, out);
            }
        }
        Node::Instance(node) => {
            for child in &node.children {
                collect_text(child, out);
            }
        }
        Node::Layer(node) => {
            for child in &node.children {
                collect_text(child, out);
            }
        }
        Node::Text(node) => {
            for part in &node.parts {
                if let Expr::Literal { value } = part
                    && let Some(text) = value.as_str()
                {
                    out.push_str(text);
                }
            }
        }
        Node::Branch(node) => {
            for arm in &node.arms {
                for child in &arm.children {
                    collect_text(child, out);
                }
            }
        }
        Node::List(node) => {
            for child in &node.children {
                collect_text(child, out);
            }
        }
        Node::RenderFunction(node) => {
            for child in &node.children {
                collect_text(child, out);
            }
        }
        Node::CreateElement(node) => {
            for child in &node.children {
                collect_text(child, out);
            }
        }
        Node::Outlet(_) | Node::Invoke(_) | Node::Placeholder(_) => {}
    }
}

fn branches(node: &Node, out: &mut Vec<m::Branch>) {
    match node {
        Node::Fragment(node) => {
            for child in &node.children {
                branches(child, out);
            }
        }
        Node::Element(node) => {
            for child in &node.children {
                branches(child, out);
            }
        }
        Node::Instance(node) => {
            for child in &node.children {
                branches(child, out);
            }
        }
        Node::Layer(node) => {
            for child in &node.children {
                branches(child, out);
            }
        }
        Node::Branch(node) => {
            out.push(node.clone());
            for arm in &node.arms {
                for child in &arm.children {
                    branches(child, out);
                }
            }
        }
        Node::List(node) => {
            for child in &node.children {
                branches(child, out);
            }
        }
        Node::RenderFunction(node) => {
            for child in &node.children {
                branches(child, out);
            }
        }
        Node::CreateElement(node) => {
            for child in &node.children {
                branches(child, out);
            }
        }
        Node::Text(_) | Node::Outlet(_) | Node::Invoke(_) | Node::Placeholder(_) => {}
    }
}

#[test]
fn literal_width_initializers_keep_both_sides_and_the_inclusive_edge() {
    let project = tempfile::tempdir().expect("fixture");
    fs::write(
        project.path().join("App.tsx"),
        r#"
import React, { useState } from "react";
import { useState as pick } from "react";

export function MaxWidth() {
  const [narrow, setNarrow] = useState(() => window.matchMedia("(max-width: 720px)").matches);
  return <main>{narrow ? <p>Deck</p> : <p>Map</p>}</main>;
}

export function MinWidth() {
  const [wide] = pick(() => matchMedia("(min-width: 720px)").matches);
  return <main>{wide ? <p>Wide</p> : <p>Compact</p>}</main>;
}

export function GlobalObject() {
  const [narrow] = React.useState(() => globalThis.matchMedia("(max-width: 720px)").matches);
  return <main>{narrow ? <em>Deck</em> : <em>Map</em>}</main>;
}

export function Returned() {
  const [narrow] = useState(() => { return window.matchMedia("(max-width: 720px)").matches });
  return <main>{String(narrow)}</main>;
}

export function NestedDoesNotShadow() {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  function helper() {
    const matchMedia = () => ({ matches: false });
    return matchMedia;
  }
  return <main>{narrow ? <p>Deck</p> : <p>Map</p>}{helper()}</main>;
}

export function Dynamic(query: string) {
  const [narrow] = useState(() => matchMedia(query).matches);
  return <main>{String(narrow)}</main>;
}

export function ColorScheme() {
  const [dark] = useState(() => matchMedia("(prefers-color-scheme: dark)").matches);
  return <main>{String(dark)}</main>;
}

export function Compound() {
  const [narrow] = useState(() => matchMedia("(max-width: 720px) and (min-width: 100px)").matches);
  return <main>{String(narrow)}</main>;
}

export function Height() {
  const [tall] = useState(() => matchMedia("(min-height: 800px)").matches);
  return <main>{String(tall)}</main>;
}

export function UnsupportedFeature() {
  const [wideGamut] = useState(() => matchMedia("(color-gamut: p3)").matches);
  return <main>{String(wideGamut)}</main>;
}

export function ViewportSize() {
  const [width] = useState(() => window.innerWidth);
  const [height] = useState(() => window.innerHeight);
  return <main>{width}x{height}</main>;
}

export function ClientWindow() {
  const [width] = useState(() => typeof window === "undefined" ? 1280 : window.innerWidth);
  return <main>{width}</main>;
}

export function SelfMedia() {
  const [narrow] = useState(() => self.matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}

export function ExtraArgument() {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)", false).matches);
  return <main>{String(narrow)}</main>;
}

export function BlockWork() {
  const [narrow] = useState(() => {
    const query = "(max-width: 720px)";
    return matchMedia(query).matches;
  });
  return <main>{String(narrow)}</main>;
}

export function LocalMedia() {
  const matchMedia = (query: string) => ({ matches: query.length > 0 });
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}

export function ParameterMedia(matchMedia: (query: string) => { matches: boolean }) {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}

export function LocalWindow() {
  const window = { matchMedia: (_query: string) => ({ matches: false }) };
  const [narrow] = useState(() => window.matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}

export function HoistedVar(flag: boolean) {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  if (flag) {
    var matchMedia = (_query: string) => ({ matches: false });
  }
  return <main>{String(narrow)}</main>;
}

export function ShadowedState() {
  const useState = (_init: () => boolean) => [false, () => {}] as const;
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}

export function AsyncArrow() {
  const [narrow] = useState(async () => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}

export function AsyncBlock() {
  const [narrow] = useState(async () => { return window.matchMedia("(max-width: 720px)").matches });
  return <main>{String(narrow)}</main>;
}

export function DefaultPattern() {
  const [narrow] = useState(({} = false) => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}

export function EmptyArray() {
  const [narrow] = useState(([] = false) => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}
"#,
    )
    .expect("fixture");
    let model = extract(project.path(), Path::new("App.tsx")).expect("extract");

    let max_width = slot(component(&model, "MaxWidth"), "narrow");
    assert_eq!(max_width.ty, TypeRef::Boolean);
    assert_eq!(
        max_width.initial,
        Some(Expr::ViewportMatches {
            min_width: None,
            max_width: Some(px(720.)),
        })
    );
    let initial = max_width.initial.as_ref().expect("initial");
    assert!(includes(initial, 719.));
    assert!(includes(initial, 720.), "max-width is inclusive at 720");
    assert!(!includes(initial, 721.));
    let mut found = Vec::new();
    branches(&component(&model, "MaxWidth").root, &mut found);
    let branch = found
        .iter()
        .find(|branch| matches!(branch.on, Expr::Slot { .. }))
        .expect("slot branch");
    assert!(
        matches!(branch.on, Expr::Slot { ref slot, ref path } if path.is_empty() && slot == &max_width.id)
    );
    let deck = branch
        .arms
        .iter()
        .find(|arm| matches!(arm.when, m::Match::Truthy(true)))
        .expect("deck arm");
    let map = branch
        .arms
        .iter()
        .find(|arm| matches!(arm.when, m::Match::Otherwise))
        .expect("map arm");
    assert_eq!(
        deck.children.iter().map(literal_text).collect::<String>(),
        "Deck"
    );
    assert_eq!(
        map.children.iter().map(literal_text).collect::<String>(),
        "Map"
    );

    let min_width = slot(component(&model, "MinWidth"), "wide");
    assert_eq!(
        min_width.initial,
        Some(Expr::ViewportMatches {
            min_width: Some(px(720.)),
            max_width: None,
        })
    );
    let initial = min_width.initial.as_ref().expect("min initial");
    assert!(!includes(initial, 719.));
    assert!(includes(initial, 720.), "min-width is inclusive at 720");
    assert!(includes(initial, 721.));

    assert!(matches!(
        slot(component(&model, "GlobalObject"), "narrow").initial,
        Some(Expr::ViewportMatches {
            max_width: Some(ref length),
            ..
        }) if length.value == 720.
    ));
    assert!(matches!(
        slot(component(&model, "Returned"), "narrow").initial,
        Some(Expr::ViewportMatches { .. })
    ));
    assert!(matches!(
        slot(component(&model, "NestedDoesNotShadow"), "narrow").initial,
        Some(Expr::ViewportMatches { .. })
    ));

    assert_eq!(
        slot(component(&model, "ColorScheme"), "dark").initial,
        Some(Expr::ViewportMedia {
            query: "(prefers-color-scheme: dark)".into(),
        })
    );
    assert_eq!(
        slot(component(&model, "Compound"), "narrow").initial,
        Some(Expr::ViewportMedia {
            query: "(max-width: 720px) and (min-width: 100px)".into(),
        })
    );
    let tall = slot(component(&model, "Height"), "tall");
    assert_eq!(tall.ty, TypeRef::Boolean);
    assert_eq!(
        tall.initial,
        Some(Expr::ViewportMedia {
            query: "(min-height: 800px)".into(),
        })
    );
    let gamut = slot(component(&model, "UnsupportedFeature"), "wideGamut");
    assert_eq!(gamut.ty, TypeRef::Boolean);
    assert_eq!(
        gamut.initial,
        Some(Expr::ViewportMedia {
            query: "(color-gamut: p3)".into(),
        })
    );
    let size = component(&model, "ViewportSize");
    assert_eq!(slot(size, "width").initial, Some(Expr::ViewportWidth));
    assert_eq!(slot(size, "height").initial, Some(Expr::ViewportHeight));
    let client_width = slot(component(&model, "ClientWindow"), "width");
    assert!(matches!(
        client_width.initial,
        Some(Expr::Conditional { .. })
    ));

    for (name, slot_name) in [
        ("Dynamic", "narrow"),
        ("SelfMedia", "narrow"),
        ("ExtraArgument", "narrow"),
        ("BlockWork", "narrow"),
        ("LocalMedia", "narrow"),
        ("ParameterMedia", "narrow"),
        ("LocalWindow", "narrow"),
        ("HoistedVar", "narrow"),
        ("ShadowedState", "narrow"),
        ("AsyncArrow", "narrow"),
        ("AsyncBlock", "narrow"),
        ("DefaultPattern", "narrow"),
        ("EmptyArray", "narrow"),
    ] {
        let initial = &slot(component(&model, name), slot_name).initial;
        assert!(
            !matches!(initial, Some(Expr::ViewportMatches { .. })),
            "{name} must stay unresolved, got {initial:?}"
        );
    }
}

#[test]
fn demo_picker_initial_media_query_is_the_768_pixel_max_width() {
    let project = tempfile::tempdir().expect("fixture");
    let map_dir = project.path().join("src/features/map");
    fs::create_dir_all(&map_dir).expect("map dir");
    fs::write(
        map_dir.join("MobileScreenDeck.tsx"),
        r#"
export type MobileViewMode = "deck" | "map";

export function MobileScreenDeck({
  mobileView,
  onSelectMobileView,
}: {
  mobileView: MobileViewMode;
  onSelectMobileView: (mode: MobileViewMode) => void;
}) {
  return (
    <section data-mobile-view={mobileView}>
      <button type="button" onClick={() => onSelectMobileView("map")}>
        Map
      </button>
    </section>
  );
}
"#,
    )
    .expect("deck");
    fs::write(
        project.path().join("src/preview.tsx"),
        r#"
import { useEffect, useState } from "react";
import { MobileScreenDeck, type MobileViewMode } from "./features/map/MobileScreenDeck";

function ScreenMap({ desktop }: { desktop: boolean }) {
  return <div data-desktop={String(desktop)} />;
}

export function MapView() {
  const [isMobile, setIsMobile] = useState(() => matchMedia("(max-width: 768px)").matches);
  const [mobileView, setMobileView] = useState<MobileViewMode>("deck");
  useEffect(() => {
    const mq = matchMedia("(max-width: 768px)");
    const onChange = () => setIsMobile(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);
  const showMobileDeck = isMobile && mobileView === "deck";
  return (
    <section className={"workspace" + (showMobileDeck ? " mobile-deck-active" : "")}>
      <div className="map">
        {showMobileDeck ? (
          <MobileScreenDeck
            mobileView={mobileView}
            onSelectMobileView={setMobileView}
          />
        ) : (
          <div className="overview-layer">
            <ScreenMap desktop={!isMobile} />
          </div>
        )}
      </div>
    </section>
  );
}
"#,
    )
    .expect("preview");
    let model = extract(project.path(), Path::new("src/preview.tsx")).expect("preview");
    let map = component(&model, "MapView");
    let mobile = slot(map, "isMobile");
    assert_eq!(mobile.ty, TypeRef::Boolean);
    assert_eq!(
        mobile.initial,
        Some(Expr::ViewportMatches {
            min_width: None,
            max_width: Some(px(768.)),
        })
    );
    let initial = mobile.initial.as_ref().expect("isMobile");
    assert!(includes(initial, 390.));
    assert!(includes(initial, 768.), "the picker query includes 768");
    assert!(!includes(initial, 769.));
    assert!(!includes(initial, 1440.));
    let view = slot(map, "mobileView");
    assert_eq!(
        view.initial,
        Some(Expr::Literal {
            value: "deck".into(),
        })
    );

    // `const showMobileDeck = isMobile && mobileView === "deck"` is already an external
    // slot. Its initial reads the two earlier slots, so the viewport query selects the
    // deck arm only after `isMobile` is a known width.
    let deck = slot(map, "showMobileDeck");
    assert_eq!(deck.kind, m::SlotKind::External);
    assert_eq!(
        deck.source.as_deref(),
        Some("isMobile && mobileView === \"deck\"")
    );
    assert_eq!(
        deck.initial,
        Some(Expr::Binary {
            operator: "&&".into(),
            left: Box::new(Expr::Slot {
                slot: mobile.id.clone(),
                path: vec![],
            }),
            right: Box::new(Expr::Binary {
                operator: "===".into(),
                left: Box::new(Expr::Slot {
                    slot: view.id.clone(),
                    path: vec![],
                }),
                right: Box::new(Expr::Literal {
                    value: "deck".into(),
                }),
            }),
        })
    );
    let position = |name: &str| {
        map.slots
            .iter()
            .position(|slot| slot.name == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    assert!(position("isMobile") < position("showMobileDeck"));
    assert!(position("mobileView") < position("showMobileDeck"));

    let mut found = Vec::new();
    branches(&map.root, &mut found);
    let branch = found
        .iter()
        .find(|branch| {
            matches!(&branch.on, Expr::Slot { slot, path } if slot == &deck.id && path.is_empty())
                || deck
                    .initial
                    .as_ref()
                    .is_some_and(|initial| &branch.on == initial)
        })
        .expect("showMobileDeck branch");
    for width in [390., 768., 769., 1440.] {
        let known = seeded(map, width);
        let value = known
            .get(&deck.id)
            .unwrap_or_else(|| panic!("showMobileDeck is unknown at {width}"));
        let arm = selected_arm(branch, value);
        let mut names = Vec::new();
        component_names(&arm.children, &mut names);
        let shows_deck = names.iter().any(|name| name.ends_with("#MobileScreenDeck"));
        assert_eq!(
            shows_deck,
            width <= 768.,
            "width {width} selected {names:?} from {value}"
        );
    }
}

#[test]
fn module_bindings_hide_match_media_and_window() {
    // Each binding is its own file. A module-level name would hide the global for every
    // component in that module, including the 720px cases above.
    let hidden = [
        (
            "const-match.tsx",
            r#"
import { useState } from "react";
const matchMedia = (_query: string) => ({ matches: true });
export function Shadowed() {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}
"#,
        ),
        (
            "function-match.tsx",
            r#"
import { useState } from "react";
function matchMedia(_query: string) {
  return { matches: false };
}
export function Shadowed() {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}
"#,
        ),
        (
            "destructured-match.tsx",
            r#"
import { useState } from "react";
const { matchMedia } = localApi;
export function Shadowed() {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}
"#,
        ),
        (
            "local-window.tsx",
            r#"
import { useState } from "react";
const window = { matchMedia: (_query: string) => ({ matches: false }) };
export function Shadowed() {
  const [narrow] = useState(() => window.matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}</main>;
}
"#,
        ),
    ];
    for (file_name, source) in hidden {
        let project = tempfile::tempdir().expect("fixture");
        fs::write(project.path().join(file_name), source).expect("fixture");
        let model = extract(project.path(), Path::new(file_name)).expect("extract");
        let initial = &slot(component(&model, "Shadowed"), "narrow").initial;
        assert!(
            !matches!(initial, Some(Expr::ViewportMatches { .. })),
            "{file_name} must stay unresolved, got {initial:?}"
        );
    }

    // A `const matchMedia` inside another function is not a module binding.
    let project = tempfile::tempdir().expect("fixture");
    fs::write(
        project.path().join("sibling.tsx"),
        r#"
import { useState } from "react";
function helper() {
  const matchMedia = () => ({ matches: false });
  return matchMedia;
}
export function StillGlobal() {
  const [narrow] = useState(() => matchMedia("(max-width: 720px)").matches);
  return <main>{String(narrow)}{helper()}</main>;
}
"#,
    )
    .expect("fixture");
    let model = extract(project.path(), Path::new("sibling.tsx")).expect("extract");
    assert!(matches!(
        slot(component(&model, "StillGlobal"), "narrow").initial,
        Some(Expr::ViewportMatches {
            max_width: Some(ref length),
            ..
        }) if length.value == 720.
    ));
}

#[test]
fn scalar_project_hooks_expose_viewport_size_initializers() {
    let project = tempfile::tempdir().expect("fixture");
    fs::write(
        project.path().join("hooks.ts"),
        r#"
import {useEffect, useState} from "react";
export function useWindowWidth(): number {
  const [width, setWidth] = useState(() =>
    typeof window === "undefined" ? 1280 : window.innerWidth,
  );
  useEffect(() => {
    const onResize = () => setWidth(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  return width;
}
"#,
    )
    .expect("hook");
    fs::write(
        project.path().join("App.tsx"),
        r#"
import {useWindowWidth} from "./hooks";
export default function App() {
  const width = useWindowWidth();
  return <main>{width}</main>;
}
"#,
    )
    .expect("app");
    let model = extract(project.path(), Path::new("App.tsx")).expect("extract");
    let width = slot(component(&model, "App"), "width");
    let Some(Expr::Conditional {
        condition,
        alternate,
        ..
    }) = &width.initial
    else {
        panic!("expected client conditional, got {:?}", width.initial)
    };
    assert!(matches!(condition.as_ref(), Expr::Binary { .. }));
    assert_eq!(alternate.as_ref(), &Expr::ViewportWidth);
}

#[test]
fn render_host_reads_are_marked_only_when_unshadowed() {
    let project = tempfile::tempdir().expect("fixture");
    fs::write(
        project.path().join("App.tsx"),
        r#"
export function DirectHost() {
  return <main>{window.innerWidth}{matchMedia("(min-height: 700px)").matches ? "tall" : "short"}</main>;
}
export function ShadowedWindow() {
  const window = { innerWidth: 1 };
  return <main>{window.innerWidth}</main>;
}
"#,
    )
    .expect("app");
    let model = extract(project.path(), Path::new("App.tsx")).expect("extract");
    let direct = serde_json::to_string(&component(&model, "DirectHost").root).expect("json");
    assert!(direct.contains("\"kind\":\"viewportWidth\""), "{direct}");
    assert!(direct.contains("(min-height: 700px)"), "{direct}");
    let shadowed = serde_json::to_string(&component(&model, "ShadowedWindow").root).expect("json");
    assert!(!shadowed.contains("viewportWidth"), "{shadowed}");
}
