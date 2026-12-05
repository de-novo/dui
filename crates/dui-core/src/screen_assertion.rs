//! Derive exact screen assertions from source-model facts.
//!
//! An assertion is emitted only for UI that the route component renders unconditionally:
//! literal text, or a literal stable attribute, outside branches and lists. Bounded prop
//! substitution follows component instances without executing application code. Conditional,
//! list-item, opaque and runtime values never become assertions.

use crate::source_model::{Component, Expr, Location, Node, SlotKind, SourceModel, TypeRef};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Where one derived fact came from.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssertionSource {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub component: String,
    pub node: String,
}

impl AssertionSource {
    fn new(location: &Location, component: &str, node: &str) -> Self {
        Self {
            file: location.file.clone(),
            line: location.line,
            column: location.column,
            component: component.to_owned(),
            node: node.to_owned(),
        }
    }
}

/// One exact, visible DOM fact expected on the captured screen.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum AssertionFact {
    Text {
        text: String,
        source: AssertionSource,
    },
    Attribute {
        name: String,
        value: String,
        source: AssertionSource,
    },
}

impl AssertionFact {
    fn key(&self) -> String {
        match self {
            Self::Text { text, .. } => format!("text\0{text}"),
            Self::Attribute { name, value, .. } => format!("attribute\0{name}\0{value}"),
        }
    }
}

/// The source-proven assertion for one concrete route.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenAssertion {
    pub route: String,
    pub screen: String,
    pub component: String,
    pub fact: AssertionFact,
}

#[derive(Clone, Debug)]
struct Candidate {
    fact: AssertionFact,
    score: u32,
}

#[derive(Clone, Default)]
struct Env {
    values: BTreeMap<String, Value>,
}

fn normalized_text(raw: &str) -> Option<String> {
    let text = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    (text.chars().count() >= 2).then_some(text)
}

fn literal_value(expr: &Expr, env: &Env, depth: usize) -> Option<Value> {
    if depth > 12 {
        return None;
    }
    match expr {
        Expr::Literal { value } => Some(value.clone()),
        Expr::Slot { slot, path } if path.is_empty() => env.values.get(slot).cloned(),
        _ => None,
    }
}

fn literal_string(expr: &Expr, env: &Env) -> Option<String> {
    literal_value(expr, env, 0)?.as_str().map(str::to_owned)
}

fn slot_reference(expr: &Expr, wanted: &str) -> bool {
    match expr {
        Expr::Slot { slot, path } if path.is_empty() => slot == wanted,
        _ => false,
    }
}

/// Conservative proof that a node-typed prop is placed on an unconditional platform element
/// or explicit outlet. Passing it into another component is not enough: that component's use
/// is another proof step and unknown targets stay unknown.
fn uses_node_slot(node: &Node, slot: &str) -> bool {
    match node {
        Node::Element(element) => {
            element
                .props
                .values()
                .any(|expr| slot_reference(expr, slot))
                || element
                    .children
                    .iter()
                    .any(|child| uses_node_slot(child, slot))
        }
        Node::CreateElement(element) => {
            element
                .props
                .values()
                .any(|expr| slot_reference(expr, slot))
                || element
                    .children
                    .iter()
                    .any(|child| uses_node_slot(child, slot))
        }
        Node::Fragment(fragment) => fragment
            .children
            .iter()
            .any(|child| uses_node_slot(child, slot)),
        Node::Layer(layer) => layer
            .children
            .iter()
            .any(|child| uses_node_slot(child, slot)),
        Node::Outlet(outlet) => outlet.slot == slot,
        Node::Instance(_)
        | Node::Text(_)
        | Node::Branch(_)
        | Node::List(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::Placeholder(_) => false,
    }
}

fn resolve_text(parts: &[Expr], env: &Env) -> Option<String> {
    let mut out = String::new();
    for part in parts {
        let value = literal_value(part, env, 0)?;
        let text = value.as_str()?;
        out.push_str(text);
    }
    normalized_text(&out)
}

fn attribute_assertion(
    component: &Component,
    node_id: &str,
    location: &Location,
    name: &str,
    expr: &Expr,
    env: &Env,
) -> Option<Candidate> {
    if !matches!(name, "id" | "data-testid" | "aria-label") {
        return None;
    }
    let value = literal_string(expr, env).filter(|v| !v.trim().is_empty())?;
    let score = match name {
        "data-testid" => 140,
        "id" => 130,
        _ => 100,
    };
    Some(Candidate {
        fact: AssertionFact::Attribute {
            name: name.to_owned(),
            value,
            source: AssertionSource::new(location, &component.id, node_id),
        },
        score,
    })
}

fn is_heading(tag: &str, role: Option<&str>) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") || role == Some("heading")
}

fn collect_node(
    node: &Node,
    component: &Component,
    model: &SourceModel,
    components: &BTreeMap<&str, &Component>,
    env: &Env,
    visiting: &mut BTreeSet<String>,
    depth: usize,
    heading: bool,
    out: &mut Vec<Candidate>,
) {
    if depth > 24 {
        return;
    }
    match node {
        Node::Text(text) => {
            if let Some(value) = resolve_text(&text.parts, env) {
                let len = value.chars().count().min(80) as u32;
                out.push(Candidate {
                    fact: AssertionFact::Text {
                        text: value,
                        source: AssertionSource::new(&text.location, &component.id, &text.id),
                    },
                    score: 20 + len + if heading { 120 } else { 0 },
                });
            }
        }
        Node::Element(element) => {
            for (name, expr) in &element.props {
                if let Some(candidate) = attribute_assertion(
                    component,
                    &element.id,
                    &element.location,
                    name,
                    expr,
                    env,
                ) {
                    out.push(candidate);
                }
            }
            let role = element
                .props
                .get("role")
                .and_then(|expr| literal_string(expr, env));
            let child_heading = heading || is_heading(&element.tag, role.as_deref());
            for child in &element.children {
                collect_node(
                    child,
                    component,
                    model,
                    components,
                    env,
                    visiting,
                    depth + 1,
                    child_heading,
                    out,
                );
            }
        }
        Node::Fragment(fragment) => {
            for child in &fragment.children {
                collect_node(
                    child,
                    component,
                    model,
                    components,
                    env,
                    visiting,
                    depth + 1,
                    heading,
                    out,
                );
            }
        }
        Node::Layer(layer) => {
            for child in &layer.children {
                collect_node(
                    child,
                    component,
                    model,
                    components,
                    env,
                    visiting,
                    depth + 1,
                    heading,
                    out,
                );
            }
        }
        Node::CreateElement(element) => {
            for child in &element.children {
                collect_node(
                    child,
                    component,
                    model,
                    components,
                    env,
                    visiting,
                    depth + 1,
                    heading,
                    out,
                );
            }
        }
        Node::Instance(instance) => {
            let Some(target) = components.get(instance.component.as_str()).copied() else {
                return;
            };
            if !visiting.insert(target.id.clone()) {
                return;
            }
            let mut child_env = env.clone();
            for slot in &target.slots {
                if slot.kind != SlotKind::Prop {
                    continue;
                }
                let value = instance
                    .props
                    .get(&slot.name)
                    .and_then(|expr| literal_value(expr, env, 0))
                    .or_else(|| {
                        slot.initial
                            .as_ref()
                            .and_then(|expr| literal_value(expr, env, 0))
                    });
                if let Some(value) = value {
                    child_env.values.insert(slot.id.clone(), value);
                }
            }
            collect_node(
                &target.root,
                target,
                model,
                components,
                &child_env,
                visiting,
                depth + 1,
                heading,
                out,
            );
            let children_rendered = target
                .slots
                .iter()
                .filter(|slot| slot.kind == SlotKind::Prop && matches!(slot.ty, TypeRef::Node))
                .any(|slot| uses_node_slot(&target.root, &slot.id));
            if children_rendered {
                for child in &instance.children {
                    collect_node(
                        child,
                        component,
                        model,
                        components,
                        env,
                        visiting,
                        depth + 1,
                        heading,
                        out,
                    );
                }
            }
            visiting.remove(&target.id);
        }
        // Branches, lists, render functions and invocations are data-dependent. They can add
        // evidence at runtime, but they never prove that the screen always contains a fact.
        Node::Branch(_)
        | Node::List(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::Placeholder(_) => {}
    }
}

fn screen_candidates(
    model: &SourceModel,
    components: &BTreeMap<&str, &Component>,
    screen_index: usize,
) -> Vec<Candidate> {
    let Some(screen) = model.screens.get(screen_index) else {
        return Vec::new();
    };
    let Some(component) = components.get(screen.component.as_str()).copied() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_node(
        &component.root,
        component,
        model,
        components,
        &Env::default(),
        &mut BTreeSet::from([component.id.clone()]),
        0,
        false,
        &mut out,
    );
    out.sort_by(|a, b| a.fact.cmp(&b.fact).then(a.score.cmp(&b.score)));
    out.dedup_by(|a, b| a.fact == b.fact);
    out
}

/// Derive one assertion for every route that has a unique unconditional source fact.
/// Facts shared by several screens are not screen evidence and are not used.
pub fn derive_assertions(model: &SourceModel) -> BTreeMap<String, ScreenAssertion> {
    let components: BTreeMap<&str, &Component> = model
        .components
        .iter()
        .map(|component| (component.id.as_str(), component))
        .collect();
    let screen_indices: Vec<usize> = model
        .screens
        .iter()
        .enumerate()
        .filter(|(_, screen)| screen.route.is_some())
        .map(|(index, _)| index)
        .collect();
    let candidates: BTreeMap<usize, Vec<Candidate>> = screen_indices
        .iter()
        .map(|index| (*index, screen_candidates(model, &components, *index)))
        .collect();
    let mut uses: BTreeMap<String, usize> = BTreeMap::new();
    for list in candidates.values() {
        let mut seen = BTreeSet::new();
        for candidate in list {
            if seen.insert(candidate.fact.key()) {
                *uses.entry(candidate.fact.key()).or_default() += 1;
            }
        }
    }
    let mut derived = BTreeMap::new();
    for index in screen_indices {
        let screen = &model.screens[index];
        let Some(route) = &screen.route else {
            continue;
        };
        let Some(best) = candidates[&index]
            .iter()
            .filter(|candidate| uses.get(&candidate.fact.key()) == Some(&1))
            .max_by_key(|candidate| candidate.score)
        else {
            continue;
        };
        derived.insert(
            route.clone(),
            ScreenAssertion {
                route: route.clone(),
                screen: screen.id.clone(),
                component: screen.component.clone(),
                fact: best.fact.clone(),
            },
        );
    }
    derived
}

/// Match a concrete captured route to a derived assertion. Exact matches win; a trailing
/// slash difference is the only normalization, because router semantics beyond that are unknown.
pub fn assertion_for_route<'a>(
    assertions: &'a BTreeMap<String, ScreenAssertion>,
    route: &str,
) -> Option<&'a ScreenAssertion> {
    if let Some(exact) = assertions.get(route) {
        return Some(exact);
    }
    let normalized = |path: &str| {
        if path.len() > 1 {
            path.trim_end_matches('/').to_owned()
        } else {
            path.to_owned()
        }
    };
    assertions
        .iter()
        .find(|(candidate, _)| normalized(candidate) == normalized(route))
        .map(|(_, assertion)| assertion)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn model(value: Value) -> SourceModel {
        serde_json::from_value(value).expect("valid source model")
    }

    fn loc(file: &str) -> Value {
        json!({"file":file,"line":1,"column":1,"start":0,"end":1})
    }

    #[test]
    fn derives_heading_text_through_literal_props_and_ignores_conditional_text() {
        let model = model(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"1"},
            "files":[],
            "screens":[{"id":"route:/apps","name":"Apps","route":"/apps","component":"src/Apps.tsx#Apps","origin":"syntax","location":loc("src/Apps.tsx")}],
            "components":[
              {"id":"src/Apps.tsx#Apps","name":"Apps","location":loc("src/Apps.tsx"),"slots":[],"root":{
                "kind":"instance","id":"a","component":"src/Page.tsx#Page",
                "props":{"title":{"kind":"literal","value":"Apps"}},
                "children":[{"kind":"branch","id":"cond","on":{"kind":"literal","value":true},"arms":[{"when":{"truthy":true},"children":[{"kind":"text","id":"hidden","parts":[{"kind":"literal","value":"Conditional"}],"location":loc("src/Apps.tsx")}]}],"location":loc("src/Apps.tsx")}],
                "location":loc("src/Apps.tsx")
              }},
              {"id":"src/Page.tsx#Page","name":"Page","location":loc("src/Page.tsx"),"slots":[{"id":"src/Page.tsx#Page.title","name":"title","kind":"prop","type":{"kind":"string"},"origin":"syntax","location":loc("src/Page.tsx")}],"root":{
                "kind":"element","id":"h","tag":"h1","children":[{"kind":"text","id":"t","parts":[{"kind":"slot","slot":"src/Page.tsx#Page.title"}],"location":loc("src/Page.tsx")}],"location":loc("src/Page.tsx")
              }}
            ]
        }));
        let assertions = derive_assertions(&model);
        let assertion = assertions.get("/apps").expect("derived");
        assert_eq!(
            assertion.fact,
            AssertionFact::Text {
                text: "Apps".into(),
                source: AssertionSource {
                    file: "src/Page.tsx".into(),
                    line: 1,
                    column: 1,
                    component: "src/Page.tsx#Page".into(),
                    node: "t".into(),
                },
            }
        );
        assert!(
            !json!(assertions).to_string().contains("Conditional"),
            "conditional text is never an assertion"
        );
    }

    #[test]
    fn shared_text_is_not_screen_evidence_but_a_unique_attribute_is() {
        let component = |id: &str, file: &str, extra: Value| {
            json!({"id":id,"name":id,"location":loc(file),"slots":[],"root":{
              "kind":"fragment","id":"root","children":[
                {"kind":"element","id":"shared","tag":"h1","children":[{"kind":"text","id":"shared-text","parts":[{"kind":"literal","value":"Dashboard"}],"location":loc(file)}],"location":loc(file)},
                extra
              ],"location":loc(file)}})
        };
        let model = model(json!({
            "schemaVersion":1,"extractor":{"name":"test","version":"1"},"files":[],
            "screens":[
              {"id":"route:/a","name":"A","route":"/a","component":"a#A","origin":"syntax","location":loc("a")},
              {"id":"route:/b","name":"B","route":"/b","component":"b#B","origin":"syntax","location":loc("b")}
            ],
            "components":[
              component("a#A","a",json!({"kind":"element","id":"unique","tag":"main","props":{"data-testid":{"kind":"literal","value":"a-screen"}},"location":loc("a")})),
              component("b#B","b",json!({"kind":"element","id":"plain","tag":"main","location":loc("b")}))
            ]
        }));
        let assertions = derive_assertions(&model);
        assert_eq!(
            assertions["/a"].fact,
            AssertionFact::Attribute {
                name: "data-testid".into(),
                value: "a-screen".into(),
                source: AssertionSource {
                    file: "a".into(),
                    line: 1,
                    column: 1,
                    component: "a#A".into(),
                    node: "unique".into(),
                },
            }
        );
        assert!(!assertions.contains_key("/b"));
    }
}
