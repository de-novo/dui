//! The class list and attributes of one source element, as far as the source proves them.

use super::evidence::ClassEvidence;
use super::inline_evidence::literal;
use super::presentation::{dom_attr_name, react_attr_value};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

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
    ["className", "class"].iter().any(|name| {
        element
            .props
            .get(*name)
            .is_some_and(|expr| !static_class_expr(expr))
    }) || element
        .prop_sources
        .iter()
        .any(prop_source_has_dynamic_class)
}

pub(super) fn element_facts(
    element: &sm::Element,
    source: Option<&sm::Node>,
    instance_attrs_closed: Option<bool>,
) -> (
    ClassEvidence,
    BTreeMap<String, String>,
    BTreeSet<String>,
    bool,
) {
    let source_element = match source {
        Some(sm::Node::Element(source)) => Some(source),
        _ => None,
    };
    if let Some(evidence) = &element.class_evidence {
        let yes = evidence
            .classes
            .iter()
            .filter(|fact| fact.presence == sm::ElementClassPresence::Present)
            .map(|fact| fact.name.clone())
            .collect::<BTreeSet<_>>();
        let maybe = evidence
            .classes
            .iter()
            .filter(|fact| fact.presence == sm::ElementClassPresence::Maybe)
            .map(|fact| fact.name.clone())
            .collect::<BTreeSet<_>>();
        let class_evidence = if evidence.closed {
            ClassEvidence::Finite {
                yes,
                maybe: maybe.clone(),
            }
        } else {
            ClassEvidence::PartiallyKnown(yes)
        };
        let mut attrs = BTreeMap::new();
        let mut unknown_attrs = BTreeSet::new();
        if evidence.closed && maybe.is_empty() {
            let known = match &class_evidence {
                ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
                    classes.clone()
                }
                ClassEvidence::Finite { yes, .. } => yes.clone(),
            };
            if !known.is_empty() {
                attrs.insert(
                    "class".into(),
                    known.iter().cloned().collect::<Vec<_>>().join(" "),
                );
            }
        } else {
            unknown_attrs.insert("class".into());
        }
        for (name, expr) in &element.props {
            if matches!(name.as_str(), "className" | "class") {
                continue;
            }
            let Some(attr) = dom_attr_name(name) else {
                continue;
            };
            match react_attr_value(&attr, expr) {
                Some(Some(value)) => {
                    attrs.insert(attr, value);
                }
                Some(None) => {}
                None => {
                    unknown_attrs.insert(attr);
                }
            }
        }
        if let Some(source) = source_element {
            for name in source.props.keys() {
                if matches!(name.as_str(), "className" | "class") {
                    continue;
                }
                let Some(attr) = dom_attr_name(name) else {
                    continue;
                };
                if !attrs.contains_key(&attr)
                    && !element.props.contains_key(name)
                    && instance_attrs_closed != Some(true)
                {
                    unknown_attrs.insert(attr);
                }
            }
        }
        return (
            class_evidence,
            attrs,
            unknown_attrs,
            open_spread_for_source(source),
        );
    }
    let open_spread = source_has_unknown_spread(source);
    let mut classes = BTreeSet::new();
    let mut class_prop_seen = false;
    let mut class_prop_missing_after_evaluation = false;
    for name in ["className", "class"] {
        if let Some(expr) = element.props.get(name) {
            if let Some(Value::String(text)) = literal(expr) {
                class_prop_seen = true;
                classes.extend(text.split_ascii_whitespace().map(str::to_owned));
            } else {
                class_prop_missing_after_evaluation = true;
            }
        } else if source_element.is_some_and(|source| source.props.contains_key(name)) {
            class_prop_missing_after_evaluation = true;
        }
    }
    let class_text = if classes.is_empty() {
        None
    } else {
        Some(classes.iter().cloned().collect::<Vec<_>>().join(" "))
    };
    let class_evidence = if open_spread || class_prop_missing_after_evaluation {
        ClassEvidence::PartiallyKnown(classes)
    } else {
        let _ = class_prop_seen;
        ClassEvidence::Closed(classes)
    };

    let mut attrs = BTreeMap::new();
    let mut unknown_attrs = BTreeSet::new();
    for (name, expr) in &element.props {
        if matches!(name.as_str(), "className" | "class") {
            continue;
        }
        let Some(attr) = dom_attr_name(name) else {
            continue;
        };
        match react_attr_value(&attr, expr) {
            Some(Some(value)) => {
                attrs.insert(attr, value);
            }
            Some(None) => {}
            None => {
                unknown_attrs.insert(attr);
            }
        }
    }
    if let Some(source) = source_element {
        for name in source.props.keys() {
            if matches!(name.as_str(), "className" | "class") {
                continue;
            }
            let Some(attr) = dom_attr_name(name) else {
                continue;
            };
            if !attrs.contains_key(&attr)
                && !element.props.contains_key(name)
                && instance_attrs_closed != Some(true)
            {
                unknown_attrs.insert(attr);
            }
        }
    }
    if let Some(class) = class_text {
        attrs.insert("class".into(), class);
    }
    (class_evidence, attrs, unknown_attrs, open_spread)
}
