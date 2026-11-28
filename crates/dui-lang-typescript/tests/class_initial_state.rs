//! Synthetic class initial state. These components are not a copy of any product source.
use dui_core::source_model::{Expr, SlotKind};
use dui_lang_typescript::{ParseCache, extract, extract_incremental};
use serde_json::Value;
use std::{fs, path::Path};

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect("write");
}

fn component<'a>(
    model: &'a dui_core::source_model::SourceModel,
    name: &str,
) -> &'a dui_core::source_model::Component {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn walk(value: &Value, visit: &mut dyn FnMut(&Value)) {
    visit(value);
    match value {
        Value::Array(items) => {
            for item in items {
                walk(item, visit);
            }
        }
        Value::Object(map) => {
            for child in map.values() {
                walk(child, visit);
            }
        }
        _ => {}
    }
}

fn json(node: &dui_core::source_model::Node) -> Value {
    serde_json::to_value(node).expect("json")
}

fn opaque_texts(root: &Value) -> Vec<String> {
    let mut texts = Vec::new();
    walk(root, &mut |node| {
        if node.get("kind").and_then(Value::as_str) == Some("opaque")
            && let Some(text) = node.get("text").and_then(Value::as_str)
        {
            texts.push(text.to_owned());
        }
    });
    texts
}

fn has_slot_path(root: &Value, path: &[&str]) -> bool {
    let mut found = false;
    walk(root, &mut |node| {
        if node.get("kind").and_then(Value::as_str) == Some("slot")
            && node
                .get("path")
                .and_then(Value::as_array)
                .is_some_and(|keys| {
                    keys.iter()
                        .filter_map(Value::as_str)
                        .eq(path.iter().copied())
                })
        {
            found = true;
        }
    });
    found
}

fn has_operator(root: &Value, operator: &str) -> bool {
    let mut found = false;
    walk(root, &mut |node| {
        if node.get("kind").and_then(Value::as_str) == Some("binary")
            && node.get("operator").and_then(Value::as_str) == Some(operator)
        {
            found = true;
        }
    });
    found
}

fn branch_forced_false(root: &Value) -> bool {
    let mut forced = false;
    walk(root, &mut |node| {
        if node.get("kind").and_then(Value::as_str) == Some("branch")
            && node.pointer("/on/kind").and_then(Value::as_str) == Some("literal")
            && node.pointer("/on/value") == Some(&Value::Bool(false))
        {
            forced = true;
        }
    });
    forced
}

const REACT: &str = "import React from \"react\";\n";

#[test]
fn constructor_record_structures_state_reads_without_folding_false() {
    let temp = tempfile::tempdir().expect("tempdir");
    write(
        temp.path(),
        "src/Gate.tsx",
        &format!(
            r#"{REACT}const EMPTY = null;
export class Gate extends React.Component<{{ child?: React.ReactNode; note?: string }}> {{
  constructor(props: {{ child?: React.ReactNode; note?: string }}) {{
    super(props);
    this.state = {{ fault: EMPTY, detail: null }};
  }}
  componentDidCatch() {{
    this.setState({{ fault: "runtime", detail: "runtime" }});
  }}
  render() {{
    if (this.state.fault !== null && "code" in this.state.fault && this.state.fault.code === "SKIP") {{
      return this.props.child;
    }}
    if (this.state.detail) {{
      return <p>{{this.props.note || "fallback"}}{{this.state.fault && this.state.fault.toString()}}</p>;
    }}
    return <section>{{this.props.child}}</section>;
  }}
}}
"#
        ),
    );
    let model = extract(temp.path(), &temp.path().join("src/Gate.tsx")).expect("extract");
    let gate = component(&model, "Gate");
    let state = gate
        .slots
        .iter()
        .find(|slot| slot.name == "state")
        .expect("state slot");
    assert_eq!(state.kind, SlotKind::Local);
    assert_eq!(state.id, "src/Gate.tsx#Gate.state");
    assert!(matches!(
        &state.initial,
        Some(Expr::Literal { value }) if value == &serde_json::json!({"detail": null, "fault": null})
    ));
    let root = json(&gate.root);
    assert!(has_slot_path(&root, &["fault"]));
    assert!(has_slot_path(&root, &["fault", "code"]));
    assert!(has_slot_path(&root, &["detail"]));
    assert!(has_operator(&root, "in"));
    assert!(has_operator(&root, "!=="));
    assert!(!branch_forced_false(&root));
    let opaque = opaque_texts(&root);
    let mut invoked = false;
    walk(&root, &mut |node| {
        if node.get("kind").and_then(Value::as_str) == Some("invoke")
            && node
                .pointer("/callee/path")
                .and_then(Value::as_array)
                .is_some_and(|path| {
                    path.iter()
                        .filter_map(Value::as_str)
                        .eq(["fault", "toString"])
                })
        {
            invoked = true;
        }
    });
    assert!(
        invoked,
        "toString stayed a callable fact, not a computed string"
    );
    for gate_text in [
        "this.state.detail",
        "this.state.fault",
        "this.state.fault !== null && \"code\" in this.state.fault && this.state.fault.code === \"SKIP\"",
    ] {
        assert!(
            !opaque.iter().any(|text| text == gate_text),
            "gate stayed opaque: {gate_text}"
        );
    }
}

#[test]
fn class_field_record_is_the_same_initial_slot() {
    let temp = tempfile::tempdir().expect("tempdir");
    write(
        temp.path(),
        "src/FieldGate.tsx",
        &format!(
            r#"{REACT}export class FieldGate extends React.Component {{
  state = {{ fault: null, detail: null }};
  render() {{
    return this.state.detail ? <b>on</b> : <i>off</i>;
  }}
}}
"#
        ),
    );
    let model = extract(temp.path(), &temp.path().join("src/FieldGate.tsx")).expect("extract");
    let gate = component(&model, "FieldGate");
    let state = gate
        .slots
        .iter()
        .find(|slot| slot.name == "state")
        .expect("state");
    assert!(matches!(
        &state.initial,
        Some(Expr::Literal { value }) if value["fault"].is_null() && value["detail"].is_null()
    ));
    assert!(has_slot_path(&json(&gate.root), &["detail"]));
    assert!(!branch_forced_false(&json(&gate.root)));
}

#[test]
fn competing_conditional_and_unknown_initials_stay_unknown() {
    let temp = tempfile::tempdir().expect("tempdir");
    write(
        temp.path(),
        "src/Negatives.tsx",
        &format!(
            r#"{REACT}const outside = globalThis.value;
let cursor = null;
cursor = null;
export class Both extends React.Component {{
  state = {{ fault: null }};
  constructor(props: object) {{
    super(props);
    this.state = {{ detail: null }};
  }}
  render() {{ return <i>{{this.state.fault}}</i>; }}
}}
export class ConstructorUpdate extends React.Component {{
  constructor(props: object) {{
    super(props);
    this.state = {{ fault: null }};
    this.setState({{ fault: null }});
  }}
  render() {{ return <i>{{this.state.fault}}</i>; }}
}}
export class ConditionalWrite extends React.Component {{
  constructor(props: {{ on?: boolean }}) {{
    super(props);
    if (props.on) this.state = {{ fault: null }};
  }}
  render() {{ return <i>{{this.state.fault}}</i>; }}
}}
export class Fallback extends React.Component {{
  constructor(props: {{ backup?: {{ fault: null }} }}) {{
    super(props);
    this.state = props.backup ?? {{ fault: null }};
  }}
  render() {{ return <i>{{this.state.fault}}</i>; }}
}}
export class Unknown extends React.Component {{
  constructor(props: object) {{
    super(props);
    this.state = {{ fault: outside }};
  }}
  render() {{ return <i>{{this.state.fault}}</i>; }}
}}
export class Reassigned extends React.Component {{
  constructor(props: object) {{
    super(props);
    this.state = {{ fault: cursor }};
  }}
  render() {{ return <i>{{this.state.fault}}</i>; }}
}}
export class MissingKey extends React.Component {{
  state = {{ fault: null }};
  render() {{ return <i>{{this.state.absent}}{{this.state?.fault}}</i>; }}
}}
export class PropNamedState extends React.Component {{
  state = {{ fault: null }};
  render() {{ return <i>{{this.props.state}}{{this.state.fault}}</i>; }}
}}
"#
        ),
    );
    let model = extract(temp.path(), &temp.path().join("src/Negatives.tsx")).expect("extract");
    for name in [
        "Both",
        "ConstructorUpdate",
        "ConditionalWrite",
        "Fallback",
        "Unknown",
        "Reassigned",
        "PropNamedState",
    ] {
        let component = component(&model, name);
        assert!(
            component
                .slots
                .iter()
                .all(|slot| slot.kind != SlotKind::Local || slot.name != "state"),
            "{name} invented a state slot"
        );
    }
    let missing = component(&model, "MissingKey");
    let state = missing
        .slots
        .iter()
        .find(|slot| slot.name == "state")
        .expect("field");
    assert!(matches!(&state.initial, Some(Expr::Literal { value }) if value["fault"].is_null()));
    let opaque = opaque_texts(&json(&missing.root));
    assert!(opaque.iter().any(|text| text == "this.state.absent"));
    assert!(
        opaque
            .iter()
            .any(|text| text.contains("this.state?.fault") || text.contains("this.state?.fault"))
    );
    assert!(!has_slot_path(&json(&missing.root), &["absent"]));
}

#[test]
fn separate_classes_keep_separate_initials() {
    let temp = tempfile::tempdir().expect("tempdir");
    write(
        temp.path(),
        "src/Pair.tsx",
        &format!(
            r#"{REACT}export class Alpha extends React.Component {{
  state = {{ fault: null }};
  render() {{ return <i>{{this.state.fault ? "a" : "b"}}</i>; }}
}}
export class Beta extends React.Component {{
  constructor(props: object) {{
    super(props);
    this.state = {{ other: 1 }};
  }}
  render() {{ return <i>{{this.state.other}}</i>; }}
}}
"#
        ),
    );
    let model = extract(temp.path(), &temp.path().join("src/Pair.tsx")).expect("extract");
    let alpha = component(&model, "Alpha");
    let beta = component(&model, "Beta");
    let alpha_state = alpha
        .slots
        .iter()
        .find(|slot| slot.name == "state")
        .expect("alpha");
    let beta_state = beta
        .slots
        .iter()
        .find(|slot| slot.name == "state")
        .expect("beta");
    assert_eq!(alpha_state.id, "src/Pair.tsx#Alpha.state");
    assert_eq!(beta_state.id, "src/Pair.tsx#Beta.state");
    assert!(
        matches!(&alpha_state.initial, Some(Expr::Literal { value }) if value["fault"].is_null())
    );
    assert!(matches!(&beta_state.initial, Some(Expr::Literal { value }) if value["other"] == 1));
    let alpha_root = json(&alpha.root).to_string();
    assert!(!alpha_root.contains("Beta.state"));
    assert!(!json(&beta.root).to_string().contains("Alpha.state"));
}

#[test]
fn edited_initial_matches_a_cold_extract_and_drops_the_old_record() {
    let temp = tempfile::tempdir().expect("tempdir");
    let entry = temp.path().join("src/Gate.tsx");
    let cold = format!(
        r#"{REACT}export class Gate extends React.Component {{
  state = {{ fault: null }};
  render() {{ return <i>{{this.state.fault ? "on" : "off"}}</i>; }}
}}
"#
    );
    let warm = cold.replace("fault: null", "fault: \"warm\"");
    write(temp.path(), "src/Gate.tsx", &cold);
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(temp.path(), &entry, &mut cache).expect("initial");
    let initial_state = component(&initial, "Gate")
        .slots
        .iter()
        .find(|slot| slot.name == "state")
        .expect("state")
        .initial
        .clone();
    write(temp.path(), "src/Gate.tsx", &warm);
    let (incremental, _) = extract_incremental(temp.path(), &entry, &mut cache).expect("warm");
    let fresh = extract(temp.path(), &entry).expect("cold");
    assert_eq!(incremental, fresh);
    assert_ne!(incremental, initial);
    let state = component(&fresh, "Gate")
        .slots
        .iter()
        .find(|slot| slot.name == "state")
        .expect("state");
    assert!(matches!(&state.initial, Some(Expr::Literal { value }) if value["fault"] == "warm"));
    assert_ne!(state.initial, initial_state);
}
