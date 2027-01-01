use dui_core::source_model as m;
use dui_lang_typescript::{extract, validate_or_degrade_components};
use std::{fs, path::Path};

fn write(dir: &Path, rel: &str, text: &str) {
    if let Some(parent) = dir.join(rel).parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(dir.join(rel), text).expect("write");
}

#[test]
fn map_callback_augmented_assignment_degrades_without_aborting_map() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
export function Bars({ items }: { items: { value: number }[] }) {
  let offset = 0;
  const rects = items.map((item) => {
    const y = offset;
    offset += item.value;
    return { y, height: item.value };
  });
  return (
    <svg>
      {rects.map((r) => (
        <rect y={r.y} height={r.height} />
      ))}
    </svg>
  );
}

export function InlineBars({ items }: { items: { value: number }[] }) {
  let offset = 0;
  return (
    <svg>
      {items.map((item) => {
        const y = offset;
        offset += item.value;
        return <rect y={y} height={item.value} />;
      })}
    </svg>
  );
}

export function PropBars({ items }: { items: { value: number }[] }) {
  let offset = 0;
  return (
    <div
      data-offsets={items.map((item) => {
        const y = offset;
        offset += item.value;
        return y;
      })}
    />
  );
}

export default function App() {
  return (
    <main>
      <h1>Dashboard</h1>
      <Bars items={[{ value: 10 }, { value: 20 }]} />
      <InlineBars items={[{ value: 10 }, { value: 20 }]} />
      <PropBars items={[{ value: 10 }, { value: 20 }]} />
    </main>
  );
}
"#,
    );

    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract succeeds");
    m::validate(&model).expect("valid model");
    assert_eq!(model.screens.len(), 1);
    assert_eq!(model.screens[0].name, "App");

    for comp_name in ["Bars", "InlineBars", "PropBars"] {
        let comp = model
            .components
            .iter()
            .find(|c| c.name == comp_name)
            .expect(comp_name);
        let offset = comp
            .slots
            .iter()
            .find(|s| s.name == "offset")
            .expect("offset slot");
        assert!(
            offset.initial.is_none(),
            "{comp_name}.offset must stay unresolved, not guessed as 0: {:?}",
            offset.initial
        );
    }

    let bars = model
        .components
        .iter()
        .find(|c| c.name == "Bars")
        .expect("Bars");
    let rects = bars
        .slots
        .iter()
        .find(|s| s.name == "rects")
        .expect("rects slot");
    assert!(
        rects.initial.is_none(),
        "Bars.rects must stay unresolved: {:?}",
        rects.initial
    );

    let prop_bars = model
        .components
        .iter()
        .find(|c| c.name == "PropBars")
        .expect("PropBars");
    let m::Node::Element(div) = &prop_bars.root else {
        panic!("expected div element");
    };
    assert!(
        matches!(div.props.get("data-offsets"), Some(m::Expr::Opaque { .. })),
        "PropBars data-offsets must degrade to opaque: {:?}",
        div.props.get("data-offsets")
    );

    let mutation_diags: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|d| d.code == "unrepresentable-mutation")
        .collect();
    assert!(
        mutation_diags.len() >= 3,
        "expected mutation diagnostics for all three components: {mutation_diags:?}"
    );
    for diag in mutation_diags {
        let loc = diag.location.as_ref().expect("diagnostic location");
        assert_eq!(loc.file, "App.tsx");
        assert!(loc.line > 0);
    }
}

#[test]
fn foreach_push_and_assignment_into_outer_locals_stay_unresolved() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
export function Summary({ items }: { items: { value: number }[] }) {
  let total = 0;
  const values: number[] = [];
  items.forEach((item) => {
    total += item.value;
    values.push(item.value);
  });
  return (
    <section>
      <span>{total}</span>
      <span>{values.length}</span>
    </section>
  );
}

export default function App() {
  return (
    <main>
      <Summary items={[{ value: 5 }, { value: 7 }]} />
    </main>
  );
}
"#,
    );

    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract succeeds");
    m::validate(&model).expect("valid model");

    let summary = model
        .components
        .iter()
        .find(|c| c.name == "Summary")
        .expect("Summary");
    for slot_name in ["total", "values"] {
        let slot = summary
            .slots
            .iter()
            .find(|s| s.name == slot_name)
            .expect(slot_name);
        assert!(
            slot.initial.is_none(),
            "Summary.{slot_name} must remain unresolved: {:?}",
            slot.initial
        );
    }

    let root_json = serde_json::to_string(&summary.root).expect("root json");
    assert!(
        !root_json.contains("\"value\":0"),
        "mutated locals must not fold to literal 0: {root_json}"
    );
    assert!(
        root_json.contains("App.tsx#Summary.total") && root_json.contains("App.tsx#Summary.values"),
        "reads of mutated locals must target unresolved slots: {root_json}"
    );

    let mutation_diags: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|d| d.code == "unrepresentable-mutation")
        .collect();
    assert_eq!(
        mutation_diags.len(),
        2,
        "expected diagnostics for both total and values mutations: {mutation_diags:?}"
    );
    for diag in mutation_diags {
        let loc = diag.location.as_ref().expect("diagnostic location");
        assert_eq!(loc.file, "App.tsx");
        assert!(loc.line > 0);
    }
}

#[test]
fn use_memo_nested_closure_mutation_degrades_to_opaque_with_diagnostic() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { useMemo } from "react";
export function MemoBars({ items }: { items: { value: number }[] }) {
  const rects = useMemo(() => {
    let offset = 0;
    return items.map((item) => {
      const y = offset;
      offset += item.value;
      return { y, height: item.value };
    });
  }, [items]);
  return (
    <svg>
      {rects.map((r) => (
        <rect y={r.y} height={r.height} />
      ))}
    </svg>
  );
}
export default function App() {
  return <main><MemoBars items={[{ value: 4 }]} /></main>;
}
"#,
    );

    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract succeeds");
    m::validate(&model).expect("valid model");
    let memo_bars = model
        .components
        .iter()
        .find(|c| c.name == "MemoBars")
        .expect("MemoBars");
    let rects = memo_bars
        .slots
        .iter()
        .find(|s| s.name == "rects")
        .expect("rects slot");
    let initial_json = serde_json::to_string(&rects.initial).expect("initial json");
    assert!(
        initial_json.contains("\"kind\":\"opaque\""),
        "useMemo closure mutation must degrade to opaque: {initial_json}"
    );
    assert!(
        !initial_json.contains("\"kind\":\"assign\""),
        "must not emit invalid cross-closure assign: {initial_json}"
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "unrepresentable-mutation"
                && d.location.as_ref().is_some_and(|l| l.file == "App.tsx")),
        "expected unrepresentable-mutation diagnostic: {:?}",
        model.diagnostics
    );
}

#[test]
fn component_validation_backstop_preserves_other_screens() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"
import { Routes, Route } from "react-router-dom";
function Home() {
  return <main><h1>Home</h1></main>;
}
function Broken({ title }: { title: string }) {
  return <section><a href="/home">{title}</a></section>;
}
export default function App() {
  return (
    <Routes>
      <Route path="/home" element={<Home />} />
      <Route path="/broken" element={<Broken title="x" />} />
    </Routes>
  );
}
"#,
    );

    let mut model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let broken = model
        .components
        .iter_mut()
        .find(|c| c.name == "Broken")
        .expect("Broken");
    broken.root = m::Node::Text(m::Text {
        id: format!("{}@bad", broken.id),
        parts: vec![m::Expr::Binding {
            name: "unbound_outer_local".into(),
            path: vec![],
        }],
        location: broken.location.clone(),
    });

    assert!(
        m::validate(&model).is_err(),
        "corrupted component fails validate"
    );
    validate_or_degrade_components(&mut model, "invalid source model")
        .expect("backstop degrades only Broken");
    m::validate(&model).expect("degraded model validates");

    assert!(
        model
            .screens
            .iter()
            .any(|s| s.route.as_deref() == Some("/home")),
        "healthy screen must survive"
    );
    let home = model
        .components
        .iter()
        .find(|c| c.name == "Home")
        .expect("Home");
    assert!(matches!(home.root, m::Node::Element(_)));

    let broken = model
        .components
        .iter()
        .find(|c| c.name == "Broken")
        .expect("Broken");
    assert!(
        matches!(broken.root, m::Node::Placeholder(_)),
        "Broken must be replaced with a placeholder: {:?}",
        broken.root
    );
    let diag = model
        .diagnostics
        .iter()
        .find(|d| d.code == "invalid-component-model")
        .expect("invalid-component-model diagnostic");
    let loc = diag.location.as_ref().expect("diagnostic location");
    assert_eq!(loc.file, "App.tsx");
    assert!(loc.line > 0);
}

#[test]
fn a_style_value_the_model_rejects_keeps_its_component() {
    let dir = tempfile::tempdir().expect("fixture");
    write(
        dir.path(),
        "App.tsx",
        r#"export default function App() { return <main><p style={{ color: "red" }}>Text</p></main>; }"#,
    );
    let mut model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let m::Node::Element(main) = &mut model.components[0].root else {
        panic!("root is an element");
    };
    let m::Node::Element(paragraph) = &mut main.children[0] else {
        panic!("child is an element");
    };
    let mut rejected = paragraph.style[0].clone();
    rejected.property = m::StyleProperty::ScrollbarWidth;
    rejected.value = m::StyleValue::Keyword {
        value: "initial".into(),
    };
    rejected.from.text = "scrollbar-width: initial".into();
    paragraph.style.push(rejected);
    assert!(m::validate(&model).is_err(), "the value is rejected");

    validate_or_degrade_components(&mut model, "invalid source model").expect("valid");
    let m::Node::Element(main) = &model.components[0].root else {
        panic!("the component stays: {:?}", model.components[0].root);
    };
    let m::Node::Element(paragraph) = &main.children[0] else {
        panic!("the element stays");
    };
    assert_eq!(paragraph.style.len(), 1, "the other declaration stays");
    let [set_aside] = &paragraph.unmodeled_style[..] else {
        panic!("one declaration set aside: {:?}", paragraph.unmodeled_style);
    };
    assert_eq!(set_aside.css_property, "scrollbar-width");
    assert_eq!(set_aside.text, "scrollbar-width: initial");
    assert!(
        model
            .diagnostics
            .iter()
            .all(|d| d.code != "invalid-component-model")
    );
}
