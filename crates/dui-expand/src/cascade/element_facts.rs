//! The class list and attributes of one source element, as far as the source proves them.

use super::element_tree::AttributeFacts;
use super::evidence::ClassEvidence;
use super::inline_evidence::literal;
use super::presentation::{dom_attr_name, react_attr_value};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The properties that hold the class list.
pub(super) const CLASS_PROPS: [&str; 2] = ["className", "class"];

fn source_has_unknown_spread(source: Option<&sm::Node>) -> bool {
    let Some(sm::Node::Element(element)) = source else {
        return false;
    };
    element.props.keys().any(|key| key.starts_with("..."))
}

fn open_spread_for_source(source: Option<&sm::Node>) -> bool {
    source_has_unknown_spread(source)
        || matches!(source, Some(sm::Node::Element(element)) if element
            .prop_sources
            .iter()
            .any(|expr| matches!(expr, sm::Expr::Opaque { .. })))
}

fn static_class_expr(expr: &sm::Expr) -> bool {
    match expr {
        sm::Expr::Literal { .. } | sm::Expr::Undefined => true,
        sm::Expr::Array { items } => items.iter().all(static_class_expr),
        sm::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            static_class_expr(condition)
                && static_class_expr(consequent)
                && static_class_expr(alternate)
        }
        sm::Expr::Unary { value, .. } => static_class_expr(value),
        sm::Expr::Binary { left, right, .. } => static_class_expr(left) && static_class_expr(right),
        sm::Expr::Object { properties } => properties.values().all(static_class_expr),
        sm::Expr::RegistryClass { registry_class } => {
            registry_class.arguments.iter().all(static_class_expr)
        }
        _ => false,
    }
}

fn prop_source_has_dynamic_class(expr: &sm::Expr) -> bool {
    match expr {
        sm::Expr::Object { properties } => ["className", "class"].iter().any(|name| {
            properties
                .get(*name)
                .is_some_and(|expr| !static_class_expr(expr))
        }),
        sm::Expr::Record { base, fields } => {
            if let Some(expr) = ["className", "class"]
                .iter()
                .find_map(|name| fields.get(*name))
            {
                !static_class_expr(expr)
            } else {
                base.as_ref().is_some_and(|base| match base.as_ref() {
                    sm::Expr::Object { .. } | sm::Expr::Record { .. } => {
                        prop_source_has_dynamic_class(base)
                    }
                    // An opaque spread record can carry a class attribute even when no
                    // local field names it.
                    _ => true,
                })
            }
        }
        sm::Expr::Array { items } => items.iter().any(prop_source_has_dynamic_class),
        sm::Expr::Literal { .. } | sm::Expr::Undefined => false,
        // Ordered prop sources are object-like by contract. When the object itself is
        // opaque, its class property is dynamic evidence rather than a closed empty set.
        _ => true,
    }
}

pub(super) fn source_has_dynamic_class(source: &sm::Node) -> bool {
    let sm::Node::Element(element) = source else {
        return false;
    };
    CLASS_PROPS.iter().any(|name| {
        element
            .props
            .get(*name)
            .is_some_and(|expr| !static_class_expr(expr))
    }) || element
        .prop_sources
        .iter()
        .any(prop_source_has_dynamic_class)
}

/// The class list and attributes of an element: what its own properties prove, and as unknown
/// the ones its source writes without a value here.
pub(super) fn element_facts(
    element: &sm::Element,
    source: Option<&sm::Node>,
    instance_attrs_closed: Option<bool>,
) -> AttributeFacts {
    let source_element = match source {
        Some(sm::Node::Element(source)) => Some(source),
        _ => None,
    };
    if let Some(evidence) = &element.class_evidence {
        let mut facts = class_evidence_facts(evidence);
        facts.read_props(element, source_element, instance_attrs_closed);
        facts.open = open_spread_for_source(source);
        return facts;
    }
    let open = source_has_unknown_spread(source);
    let mut classes = BTreeSet::new();
    let mut unproven_class = false;
    for name in CLASS_PROPS {
        if let Some(expr) = element.props.get(name) {
            if let Some(Value::String(text)) = literal(expr) {
                classes.extend(text.split_ascii_whitespace().map(str::to_owned));
            } else {
                unproven_class = true;
            }
        } else if source_element.is_some_and(|source| source.props.contains_key(name)) {
            unproven_class = true;
        }
    }
    let class_text = (!classes.is_empty()).then(|| class_attribute_text(&classes));
    let mut facts = AttributeFacts {
        classes: if open || unproven_class {
            ClassEvidence::PartiallyKnown(classes)
        } else {
            ClassEvidence::Closed(classes)
        },
        attrs: BTreeMap::new(),
        unknown_attrs: BTreeSet::new(),
        open,
    };
    facts.read_props(element, source_element, instance_attrs_closed);
    if let Some(class) = class_text {
        facts.attrs.insert("class".into(), class);
    }
    facts
}

fn class_attribute_text(classes: &BTreeSet<String>) -> String {
    classes.iter().cloned().collect::<Vec<_>>().join(" ")
}

/// The class list an execution recorded, and the `class` attribute it proves.
fn class_evidence_facts(evidence: &sm::ElementClassEvidence) -> AttributeFacts {
    let named = |presence| {
        evidence
            .classes
            .iter()
            .filter(|fact| fact.presence == presence)
            .map(|fact| fact.name.clone())
            .collect::<BTreeSet<_>>()
    };
    let yes = named(sm::ElementClassPresence::Present);
    let maybe = named(sm::ElementClassPresence::Maybe);
    let mut attrs = BTreeMap::new();
    let mut unknown_attrs = BTreeSet::new();
    if !evidence.closed || !maybe.is_empty() {
        unknown_attrs.insert("class".into());
    } else if !yes.is_empty() {
        attrs.insert("class".into(), class_attribute_text(&yes));
    }
    AttributeFacts {
        classes: if evidence.closed {
            ClassEvidence::Finite { yes, maybe }
        } else {
            ClassEvidence::PartiallyKnown(yes)
        },
        attrs,
        unknown_attrs,
        open: true,
    }
}

impl AttributeFacts {
    /// Reads every property but the class list as the attribute it sets.
    fn read_props(
        &mut self,
        element: &sm::Element,
        source: Option<&sm::Element>,
        instance_attrs_closed: Option<bool>,
    ) {
        let attribute = |name: &str| {
            (!CLASS_PROPS.contains(&name))
                .then(|| dom_attr_name(name))
                .flatten()
        };
        for (name, expr) in &element.props {
            let Some(attr) = attribute(name) else {
                continue;
            };
            match react_attr_value(&attr, expr) {
                Some(Some(value)) => {
                    self.attrs.insert(attr, value);
                }
                Some(None) => {}
                None => {
                    self.unknown_attrs.insert(attr);
                }
            }
        }
        for name in source.iter().flat_map(|source| source.props.keys()) {
            let Some(attr) = attribute(name) else {
                continue;
            };
            if !self.attrs.contains_key(&attr)
                && !element.props.contains_key(name)
                && instance_attrs_closed != Some(true)
            {
                self.unknown_attrs.insert(attr);
            }
        }
    }
}
