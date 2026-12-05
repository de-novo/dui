use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

fn extract_source(source: &str) -> m::SourceModel {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(dir.path().join("App.tsx"), source).expect("entry");
    extract(dir.path(), Path::new("App.tsx")).expect("extract")
}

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

fn object_fields<'a>(expr: &'a m::Expr) -> &'a std::collections::BTreeMap<String, m::Expr> {
    match expr {
        m::Expr::Object { properties } => properties,
        other => panic!("expected object, got {other:?}"),
    }
}

fn literal_string(expr: &m::Expr) -> Option<&str> {
    match expr {
        m::Expr::Literal { value } => value.as_str(),
        _ => None,
    }
}

fn button_label(node: &m::Node) -> String {
    match node {
        m::Node::Fragment(fragment) => fragment.children.iter().map(button_label).collect(),
        m::Node::Element(element) => element.children.iter().map(button_label).collect(),
        m::Node::Layer(layer) => layer.children.iter().map(button_label).collect(),
        m::Node::Instance(instance) => instance.children.iter().map(button_label).collect(),
        m::Node::Text(text) => text
            .parts
            .iter()
            .map(|part| literal_string(part).unwrap_or(""))
            .collect(),
        m::Node::Branch(branch) => branch
            .arms
            .iter()
            .flat_map(|arm| arm.children.iter().map(button_label))
            .collect(),
        m::Node::List(list) => list.children.iter().map(button_label).collect(),
        m::Node::Outlet(_) => String::new(),
        m::Node::RenderFunction(function) => function.children.iter().map(button_label).collect(),
        m::Node::Invoke(_) => String::new(),
        m::Node::CreateElement(element) => element.children.iter().map(button_label).collect(),
        m::Node::Placeholder(placeholder) => format!("placeholder:{}", placeholder.reason),
    }
}

fn button_type(node: &m::Node) -> Option<&m::Expr> {
    match node {
        m::Node::Element(element) if element.tag == "button" => element.props.get("type"),
        m::Node::Fragment(fragment) => fragment.children.iter().find_map(button_type),
        m::Node::Element(element) => element.children.iter().find_map(button_type),
        m::Node::Layer(layer) => layer.children.iter().find_map(button_type),
        m::Node::Instance(instance) => instance.children.iter().find_map(button_type),
        m::Node::Branch(branch) => branch
            .arms
            .iter()
            .flat_map(|arm| &arm.children)
            .find_map(button_type),
        m::Node::List(list) => list.children.iter().find_map(button_type),
        m::Node::RenderFunction(function) => function.children.iter().find_map(button_type),
        m::Node::CreateElement(element) => element.children.iter().find_map(button_type),
        m::Node::Text(_) | m::Node::Outlet(_) | m::Node::Invoke(_) | m::Node::Placeholder(_) => {
            None
        }
    }
}

fn assert_retry_template(expr: &m::Expr, label: &str) {
    let m::Expr::NodeValue { node } = expr else {
        panic!("expected an element value, got {expr:?}");
    };
    assert!(
        !matches!(node.as_ref(), m::Node::RenderFunction(_)),
        "an element value is not a callable template"
    );
    assert_eq!(button_label(node).trim(), label);
    assert_eq!(
        button_type(node).and_then(literal_string),
        Some("button"),
        "retry control keeps type=button"
    );
    assert!(
        !button_label(node).contains("placeholder:"),
        "closed button must not become a placeholder"
    );
}

fn instances<'a>(node: &'a m::Node, out: &mut Vec<&'a m::Instance>) {
    match node {
        m::Node::Fragment(fragment) => {
            for child in &fragment.children {
                instances(child, out);
            }
        }
        m::Node::Element(element) => {
            for child in &element.children {
                instances(child, out);
            }
        }
        m::Node::Layer(layer) => {
            for child in &layer.children {
                instances(child, out);
            }
        }
        m::Node::Instance(instance) => {
            out.push(instance);
            for child in &instance.children {
                instances(child, out);
            }
        }
        m::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    instances(child, out);
                }
            }
        }
        m::Node::List(list) => {
            for child in &list.children {
                instances(child, out);
            }
        }
        m::Node::RenderFunction(function) => {
            for child in &function.children {
                instances(child, out);
            }
        }
        m::Node::CreateElement(element) => {
            for child in &element.children {
                instances(child, out);
            }
        }
        m::Node::Text(_) | m::Node::Outlet(_) | m::Node::Invoke(_) | m::Node::Placeholder(_) => {}
    }
}

fn prop_string<'a>(instance: &'a m::Instance, name: &str) -> Option<&'a str> {
    instance.props.get(name).and_then(literal_string)
}

#[test]
fn indexed_factory_fields_stay_independent() {
    let model = extract_source(
        r#"
const defaults = {
  failed: () => ({
    title: "Could not load the list",
    detail: "The request did not finish.",
    action: <button type="button">Retry</button>,
  }),
  empty: () => ({
    title: "Nothing is waiting",
    detail: "There are no rows in this view.",
  }),
  partial: () => ({
    title: "Partial",
    detail: label,
  }),
} as const;
let mutable = {
  failed: () => ({ title: "nope" }),
};
const withArgs = {
  failed: (extra) => ({ title: extra }),
};
const spreadDict = { ...defaults };
function Status({ kind, title, detail, action }: { kind: string; title?: string; detail?: string; action?: any }) {
  const base = defaults[kind]();
  const resolvedTitle = title ?? base.title;
  const resolvedDetail = detail ?? base.detail;
  const shownAction = action ?? base.action;
  const literalKey = defaults["failed"]();
  const parameterized = withArgs[kind]();
  const extraArgs = defaults[kind](kind);
  const fromLet = mutable[kind]();
  const computed = defaults[missing]();
  const spread = spreadDict[kind]();
  let rebound = defaults[kind]();
  return <section><h1>{resolvedTitle}</h1><p>{resolvedDetail}</p>{shownAction}</section>;
}
function Other({ kind }: { kind: string }) {
  const base = defaults[kind]("extra");
  return <p>{kind}</p>;
}
export default function Page() {
  return <main>
    <Status kind="failed" />
    <Status kind="failed" title="Custom title" detail="Custom detail" action={<button type="button">Open</button>} />
    <Status kind="empty" />
  </main>;
}
"#,
    );
    let status = component(&model, "Status");
    assert!(slot(status, "title").optional);
    assert!(slot(status, "detail").optional);
    assert!(slot(status, "action").optional);

    let base = slot(status, "base");
    assert_eq!(base.kind, m::SlotKind::Local);
    let m::Expr::Index { object, key } = base.initial.as_ref().expect("base initial") else {
        panic!("base initial must be an index: {:?}", base.initial);
    };
    assert!(matches!(key.as_ref(), m::Expr::Slot { path, .. } if path.is_empty()));
    let dictionary = object_fields(object);
    let failed = object_fields(dictionary.get("failed").expect("failed status"));
    assert_eq!(
        literal_string(failed.get("title").expect("failed title")),
        Some("Could not load the list")
    );
    assert_retry_template(failed.get("action").expect("failed action"), "Retry");
    let empty = object_fields(dictionary.get("empty").expect("empty status"));
    assert!(
        !empty.contains_key("action"),
        "an omitted action stays absent rather than null"
    );
    let partial = object_fields(dictionary.get("partial").expect("partial status"));
    assert_eq!(
        literal_string(partial.get("title").expect("partial title")),
        Some("Partial")
    );
    assert_eq!(
        partial.get("detail"),
        Some(&m::Expr::Opaque {
            text: "label".into(),
            reads: vec![],
        })
    );

    let shown = slot(status, "shownAction");
    let m::Expr::Binary {
        operator,
        left,
        right,
    } = shown.initial.as_ref().expect("shownAction initial")
    else {
        panic!(
            "shownAction must keep the nullish default: {:?}",
            shown.initial
        );
    };
    assert_eq!(operator, "??");
    assert!(matches!(left.as_ref(), m::Expr::Slot { path, .. } if path.is_empty()));
    assert!(matches!(
        right.as_ref(),
        m::Expr::Slot { path, .. } if path.len() == 1 && path[0] == "action"
    ));

    let literal_key = slot(status, "literalKey");
    assert_eq!(literal_key.kind, m::SlotKind::Local);
    let m::Expr::Index { key, .. } = literal_key.initial.as_ref().expect("literal key") else {
        panic!("string key must stay an index");
    };
    assert_eq!(literal_string(key), Some("failed"));

    for name in [
        "parameterized",
        "extraArgs",
        "fromLet",
        "computed",
        "spread",
        "rebound",
    ] {
        let external = slot(status, name);
        assert_eq!(external.kind, m::SlotKind::External, "{name}");
        assert!(external.initial.is_none(), "{name} must not invent a value");
    }
    let other = slot(component(&model, "Other"), "base");
    assert_eq!(other.kind, m::SlotKind::External);
    assert!(other.initial.is_none());

    let mut page_instances = Vec::new();
    instances(&component(&model, "Page").root, &mut page_instances);
    let explicit = page_instances
        .iter()
        .find(|instance| instance.props.contains_key("action"))
        .expect("explicit action instance");
    assert_retry_template(explicit.props.get("action").expect("action"), "Open");
    assert_eq!(prop_string(explicit, "title"), Some("Custom title"));
}

#[test]
fn public_fixture_records_fallback_and_explicit_action() {
    let model = extract_source(include_str!(
        "../../../fixtures/factory-defaults/src/App.tsx"
    ));
    let status = component(&model, "Status");
    assert!(slot(status, "title").optional);
    let base = slot(status, "base");
    assert_eq!(base.kind, m::SlotKind::Local);
    let m::Expr::Index { object, .. } = base.initial.as_ref().expect("base") else {
        panic!("public fixture base must be an index");
    };
    let dictionary = object_fields(object);
    let failed = object_fields(dictionary.get("failed").expect("failed"));
    assert_eq!(
        literal_string(failed.get("title").expect("title")),
        Some("Could not load the list")
    );
    assert_retry_template(failed.get("action").expect("action"), "Retry");
    assert!(!object_fields(dictionary.get("empty").expect("empty")).contains_key("action"));
    let shown = slot(status, "shownAction");
    assert!(matches!(
        &shown.initial,
        Some(m::Expr::Binary { operator, .. }) if operator == "??"
    ));

    let mut page_instances = Vec::new();
    instances(&component(&model, "Page").root, &mut page_instances);
    let status_instances: Vec<_> = page_instances
        .iter()
        .filter(|instance| instance.component.ends_with("#Status"))
        .collect();
    assert_eq!(status_instances.len(), 3);
    let explicit = status_instances
        .iter()
        .find(|instance| prop_string(instance, "caseId") == Some("explicit"))
        .expect("explicit case");
    assert_retry_template(explicit.props.get("action").expect("action"), "Open");
    assert_eq!(prop_string(explicit, "title"), Some("Custom title"));
}

fn opaque_text(expr: &m::Expr) -> Option<&str> {
    match expr {
        m::Expr::Opaque { text, reads } if reads.is_empty() => Some(text),
        _ => None,
    }
}

fn assert_opaque(expr: &m::Expr, text: &str) {
    assert_eq!(opaque_text(expr), Some(text), "opaque field: {expr:?}");
}

fn index_fields<'a>(slot_value: &'a m::Slot) -> &'a std::collections::BTreeMap<String, m::Expr> {
    assert_eq!(slot_value.kind, m::SlotKind::Local, "{}", slot_value.name);
    let m::Expr::Index { object, .. } = slot_value.initial.as_ref().unwrap_or_else(|| {
        panic!("{} has no initial", slot_value.name);
    }) else {
        panic!(
            "{} initial is not an index: {:?}",
            slot_value.name, slot_value.initial
        );
    };
    object_fields(object)
}

fn assert_unresolved_pair(fields: &std::collections::BTreeMap<String, m::Expr>) {
    assert_opaque(
        fields.get("title").expect("title"),
        "words[\"error.title\"]()",
    );
    assert_opaque(
        fields.get("action").expect("action"),
        "words[\"error.retry\"]()",
    );
    assert!(
        !fields.contains_key("detail"),
        "an omitted detail stays absent"
    );
    let rendered = format!("{fields:?}");
    assert!(
        !rendered.contains("Could not load the list"),
        "the accessor return is not copied"
    );
    assert!(
        !rendered.contains("\"Retry\""),
        "the retry label is not copied"
    );
}

#[test]
fn opaque_factory_fields_keep_present_keys() {
    let source = include_str!("../../../fixtures/field-shape/src/App.tsx");
    assert!(source.contains("Could not load the list"));
    assert!(source.contains("() => \"Retry\""));
    let model = extract_source(source);

    let plain = component(&model, "PlainStatus");
    let dictionary = index_fields(slot(plain, "base"));
    let failed = object_fields(dictionary.get("failed").expect("failed"));
    assert_unresolved_pair(failed);
    let noted = object_fields(dictionary.get("noted").expect("noted"));
    assert_opaque(
        noted.get("detail").expect("detail"),
        "words[\"noted.detail\"]()",
    );
    assert!(noted.contains_key("title") && noted.contains_key("action"));
    let empty = object_fields(dictionary.get("empty").expect("empty"));
    assert_opaque(
        empty.get("title").expect("empty title"),
        "words[\"empty.title\"]()",
    );
    assert!(!empty.contains_key("action"));
    assert!(!empty.contains_key("detail"));

    for name in ["TypedStatus", "AssertedStatus", "AnnotatedStatus"] {
        let status = component(&model, name);
        let fields = object_fields(
            index_fields(slot(status, "base"))
                .get("failed")
                .unwrap_or_else(|| panic!("{name} failed")),
        );
        assert_unresolved_pair(fields);
    }

    let restored = object_fields(
        index_fields(slot(component(&model, "RestoredStatus"), "base"))
            .get("failed")
            .expect("restored failed"),
    );
    assert_eq!(
        literal_string(restored.get("title").expect("kept")),
        Some("Kept")
    );
    assert_opaque(
        restored.get("action").expect("restored action"),
        "words[\"error.retry\"]()",
    );

    let boundaries = component(&model, "Boundaries");
    for name in ["fromAsync", "fromBranch"] {
        let external = slot(boundaries, name);
        assert_eq!(external.kind, m::SlotKind::External, "{name}");
        assert!(external.initial.is_none(), "{name}");
    }
    let mixed = index_fields(slot(boundaries, "fromMixed"));
    assert!(!mixed.contains_key("failed"), "async status stays omitted");
    assert!(mixed.contains_key("empty"));

    let shown = slot(component(&model, "Override"), "shown");
    let m::Expr::Conditional {
        condition,
        consequent,
        alternate,
    } = shown.initial.as_ref().expect("shown")
    else {
        panic!("shown must be a conditional: {:?}", shown.initial);
    };
    let m::Expr::Binary {
        operator,
        left,
        right,
    } = condition.as_ref()
    else {
        panic!("condition must compare the caller: {condition:?}");
    };
    assert_eq!(operator, "===");
    assert!(matches!(left.as_ref(), m::Expr::Slot { path, .. } if path.is_empty()));
    assert!(matches!(right.as_ref(), m::Expr::Undefined));
    assert!(matches!(
        consequent.as_ref(),
        m::Expr::Slot { path, .. } if *path == ["action"]
    ));
    assert!(matches!(alternate.as_ref(), m::Expr::Slot { path, .. } if path.is_empty()));

    let mut page_instances = Vec::new();
    instances(&component(&model, "Page").root, &mut page_instances);
    let element = page_instances
        .iter()
        .find(|instance| prop_string(instance, "caseId") == Some("element"))
        .expect("element case");
    let element_action = element.props.get("action").expect("element action");
    let m::Expr::NodeValue { node } = element_action else {
        panic!("an element prop is a node value, got {element_action:?}");
    };
    assert!(!matches!(node.as_ref(), m::Node::RenderFunction(_)));
    assert_eq!(button_label(node).trim(), "element");
    let callable = page_instances
        .iter()
        .find(|instance| prop_string(instance, "caseId") == Some("callable"))
        .expect("callable case");
    let m::Expr::Template { node } = callable.props.get("action").expect("callable action") else {
        panic!(
            "a zero-arg arrow stays a template: {:?}",
            callable.props.get("action")
        );
    };
    assert!(matches!(node.as_ref(), m::Node::RenderFunction(_)));
    assert_eq!(button_label(node).trim(), "never invoked");
}
