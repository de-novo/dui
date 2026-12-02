//! Pure per-instance evaluation of additive built-CSS cascade evidence.

use crate::Viewport;
use dui_core::source_model::{self as sm, accepts_style_value};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const CASCADE_REASON: &str = "Cannot prove the winning built CSS cascade";

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssCascadeReport {
    pub decided_winner: u64,
    pub decided_absent: u64,
    pub still_unresolved: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub still_unresolved_by_reason: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<BuiltCssCascadeRowReport>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssCascadeRowReport {
    pub node_id: String,
    pub property: sm::StyleProperty,
    pub css_property: String,
    pub outcome: &'static str,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Tri {
    No,
    Maybe,
    Yes,
}

impl Tri {
    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::No, _) | (_, Self::No) => Self::No,
            (Self::Yes, Self::Yes) => Self::Yes,
            _ => Self::Maybe,
        }
    }
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Maybe,
        }
    }
    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Maybe => Self::Maybe,
        }
    }
}

#[derive(Clone, Debug)]
enum ClassEvidence {
    Closed(BTreeSet<String>),
    PartiallyKnown(BTreeSet<String>),
    Finite {
        yes: BTreeSet<String>,
        maybe: BTreeSet<String>,
    },
}

impl ClassEvidence {
    fn contains(&self, class: &str) -> Tri {
        match self {
            Self::Closed(classes) | Self::PartiallyKnown(classes) if classes.contains(class) => {
                Tri::Yes
            }
            Self::Finite { yes, .. } if yes.contains(class) => Tri::Yes,
            Self::Finite { maybe, .. } if maybe.contains(class) => Tri::Maybe,
            Self::Closed(_) => Tri::No,
            Self::Finite { .. } => Tri::No,
            Self::PartiallyKnown(_) => Tri::Maybe,
        }
    }
}

#[derive(Clone, Debug)]
struct ElementRecord {
    tag: String,
    classes: ClassEvidence,
    attrs: BTreeMap<String, String>,
    unknown_attrs: BTreeSet<String>,
    attrs_open: bool,
    parent: Option<usize>,
    children: Vec<usize>,
    positional_unknown: bool,
    empty: Tri,
}

struct ElementTree {
    elements: Vec<ElementRecord>,
    by_id: BTreeMap<String, usize>,
}

impl ElementTree {
    fn element(&self, index: usize) -> &ElementRecord {
        &self.elements[index]
    }
    fn ancestors(&self, index: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.element(index).parent;
        while let Some(current) = at {
            out.push(current);
            at = self.element(current).parent;
        }
        out
    }
}

fn location_key(location: &sm::Location) -> (String, u32, u32, u32, u32) {
    (
        location.file.clone(),
        location.line,
        location.column,
        location.start,
        location.end,
    )
}

fn index_source_nodes(model: &sm::SourceModel) -> BTreeMap<(String, u32, u32, u32, u32), sm::Node> {
    fn visit(node: &sm::Node, out: &mut BTreeMap<(String, u32, u32, u32, u32), sm::Node>) {
        out.entry(location_key(node.location()))
            .or_insert_with(|| node.clone());
        for child in node.children() {
            visit(child, out);
        }
    }
    let mut out = BTreeMap::new();
    for component in &model.components {
        visit(&component.root, &mut out);
    }
    out
}

fn literal(expr: &sm::Expr) -> Option<&Value> {
    match expr {
        sm::Expr::Literal { value } => Some(value),
        _ => None,
    }
}

fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(true) => Some(String::new()),
        _ => None,
    }
}

fn dom_attr_name(name: &str) -> Option<String> {
    if name == "children"
        || name == "key"
        || name == "ref"
        || name == "style"
        || name.starts_with("on")
        || name.starts_with("...")
    {
        return None;
    }
    let name = match name {
        "className" | "class" => "class",
        "htmlFor" => "for",
        other => other,
    };
    Some(name.to_ascii_lowercase())
}

fn source_has_unknown_spread(source: Option<&sm::Node>) -> bool {
    let Some(sm::Node::Element(element)) = source else {
        return false;
    };
    element.props.keys().any(|key| key.starts_with("..."))
}

fn open_spread_for_source(source: Option<&sm::Node>) -> bool {
    source_has_unknown_spread(source)
}

fn element_facts(
    element: &sm::Element,
    source: Option<&sm::Node>,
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
            match literal(expr).and_then(scalar_text) {
                Some(value) => {
                    attrs.insert(attr, value);
                }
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
                if !attrs.contains_key(&attr) && !element.props.contains_key(name) {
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
        match literal(expr).and_then(scalar_text) {
            Some(value) => {
                attrs.insert(attr, value);
            }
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
            if !attrs.contains_key(&attr) && !element.props.contains_key(name) {
                unknown_attrs.insert(attr);
            }
        }
    }
    if let Some(class) = class_text {
        attrs.insert("class".into(), class);
    }
    (class_evidence, attrs, unknown_attrs, open_spread)
}

fn document_node_facts(
    source_index: &BTreeMap<(String, u32, u32, u32, u32), sm::Node>,
    tag: &str,
) -> (
    ClassEvidence,
    BTreeMap<String, String>,
    BTreeSet<String>,
    bool,
) {
    for node in source_index.values() {
        if let sm::Node::Element(element) = node {
            if element.tag.eq_ignore_ascii_case(tag) {
                let (classes, attrs, unknown_attrs, open) = element_facts(element, Some(node));
                if !open {
                    let known = match &classes {
                        ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
                            classes.clone()
                        }
                        ClassEvidence::Finite { yes, .. } => yes.clone(),
                    };
                    return (ClassEvidence::Closed(known), attrs, unknown_attrs, false);
                }
                return (classes, attrs, unknown_attrs, open);
            }
        }
    }
    (
        ClassEvidence::PartiallyKnown(BTreeSet::new()),
        BTreeMap::new(),
        BTreeSet::new(),
        true,
    )
}

fn add_synthetic(
    elements: &mut Vec<ElementRecord>,
    _id: &str,
    tag: &str,
    classes: BTreeSet<String>,
    parent: Option<usize>,
) -> usize {
    let index = elements.len();
    elements.push(ElementRecord {
        tag: tag.into(),
        classes: ClassEvidence::PartiallyKnown(classes),
        attrs: BTreeMap::new(),
        unknown_attrs: BTreeSet::new(),
        attrs_open: true,
        parent,
        children: Vec::new(),
        positional_unknown: false,
        empty: Tri::No,
    });
    if let Some(parent) = parent {
        elements[parent].children.push(index);
    }
    index
}

fn build_tree(
    root: &sm::Node,
    source_index: &BTreeMap<(String, u32, u32, u32, u32), sm::Node>,
    color_scheme: Option<sm::ColorScheme>,
    dom_attrs_closed: &BTreeMap<String, bool>,
) -> ElementTree {
    let mut elements = Vec::new();
    let mut root_classes = BTreeSet::new();
    if let Some(scheme) = color_scheme {
        root_classes.insert(
            match scheme {
                sm::ColorScheme::Light => "light",
                sm::ColorScheme::Dark => "dark",
            }
            .to_owned(),
        );
    }
    let html = add_synthetic(
        &mut elements,
        "document:html",
        "html",
        BTreeSet::new(),
        None,
    );
    let body = add_synthetic(
        &mut elements,
        "document:body",
        "body",
        BTreeSet::new(),
        Some(html),
    );
    let (html_classes, html_attrs, html_unknown, html_open) =
        document_node_facts(source_index, "html");
    elements[html].classes = html_classes;
    match &mut elements[html].classes {
        ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
            for class in root_classes {
                classes.insert(class);
            }
        }
        ClassEvidence::Finite { yes, .. } => {
            for class in root_classes {
                yes.insert(class);
            }
        }
    }
    elements[html].attrs = html_attrs;
    elements[html].unknown_attrs = html_unknown;
    elements[html].attrs_open = html_open;
    let (body_classes, body_attrs, body_unknown, body_open) =
        document_node_facts(source_index, "body");
    elements[body].classes = body_classes;
    elements[body].attrs = body_attrs;
    elements[body].unknown_attrs = body_unknown;
    elements[body].attrs_open = body_open;
    let mut by_id = BTreeMap::new();
    let mut uncertain_children: BTreeMap<usize, bool> = BTreeMap::new();

    fn visit(
        node: &sm::Node,
        parent: usize,
        elements: &mut Vec<ElementRecord>,
        by_id: &mut BTreeMap<String, usize>,
        source_index: &BTreeMap<(String, u32, u32, u32, u32), sm::Node>,
        uncertain_children: &mut BTreeMap<usize, bool>,
        dom_attrs_closed: &BTreeMap<String, bool>,
    ) {
        match node {
            sm::Node::Element(element) => {
                let source = source_index.get(&location_key(&element.location));
                let (mut classes, attrs, unknown_attrs, mut attrs_open) =
                    element_facts(element, source);
                if let Some(closed) = dom_attrs_closed.get(&element.id) {
                    attrs_open = !*closed;
                    let class_value_proven = ["className", "class"].iter().any(|name| {
                        element
                            .props
                            .get(*name)
                            .and_then(literal)
                            .is_some_and(|value| value.is_string())
                    });
                    let source_class_unproven = source
                        .is_some_and(|source| {
                            matches!(source, sm::Node::Element(source_element) if ["className", "class"].iter().any(|name| source_element.props.contains_key(*name)))
                        })
                        && !class_value_proven;
                    if *closed && !source_class_unproven {
                        let known = match &classes {
                            ClassEvidence::Closed(classes)
                            | ClassEvidence::PartiallyKnown(classes) => classes.clone(),
                            ClassEvidence::Finite { yes, .. } => yes.clone(),
                        };
                        classes = ClassEvidence::Closed(known);
                    }
                }
                let index = elements.len();
                let empty = if element.children.is_empty() {
                    Tri::Yes
                } else if element
                    .children
                    .iter()
                    .any(|child| matches!(child, sm::Node::Placeholder(_)))
                {
                    Tri::Maybe
                } else {
                    Tri::No
                };
                elements.push(ElementRecord {
                    tag: element.tag.to_ascii_lowercase(),
                    classes,
                    attrs,
                    unknown_attrs,
                    attrs_open,
                    parent: Some(parent),
                    children: Vec::new(),
                    positional_unknown: false,
                    empty,
                });
                elements[parent].children.push(index);
                by_id.insert(element.id.clone(), index);
                for child in &element.children {
                    visit(
                        child,
                        index,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_attrs_closed,
                    );
                }
            }
            sm::Node::Text(_) => {}
            sm::Node::Fragment(fragment) => {
                for child in &fragment.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_attrs_closed,
                    );
                }
            }
            sm::Node::Layer(layer) => {
                for child in &layer.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_attrs_closed,
                    );
                }
            }
            sm::Node::Placeholder(_) => {
                uncertain_children.insert(parent, true);
            }
            sm::Node::Instance(instance) => {
                uncertain_children.insert(parent, true);
                for child in &instance.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_attrs_closed,
                    );
                }
            }
            sm::Node::Branch(branch) => {
                uncertain_children.insert(parent, true);
                for arm in &branch.arms {
                    for child in &arm.children {
                        visit(
                            child,
                            parent,
                            elements,
                            by_id,
                            source_index,
                            uncertain_children,
                            dom_attrs_closed,
                        );
                    }
                }
            }
            sm::Node::List(list) => {
                uncertain_children.insert(parent, true);
                for child in &list.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_attrs_closed,
                    );
                }
            }
            sm::Node::RenderFunction(function) => {
                uncertain_children.insert(parent, true);
                for child in &function.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_attrs_closed,
                    );
                }
            }
            sm::Node::CreateElement(create) => {
                uncertain_children.insert(parent, true);
                for child in &create.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_attrs_closed,
                    );
                }
            }
            sm::Node::Outlet(_) | sm::Node::Invoke(_) => {
                uncertain_children.insert(parent, true);
            }
        }
    }
    visit(
        root,
        body,
        &mut elements,
        &mut by_id,
        source_index,
        &mut uncertain_children,
        dom_attrs_closed,
    );
    for (parent, uncertain) in uncertain_children {
        if uncertain {
            let children = elements[parent].children.clone();
            for child in children {
                elements[child].positional_unknown = true;
            }
            if elements[parent].empty == Tri::Yes {
                elements[parent].empty = Tri::Maybe;
            }
        }
    }
    ElementTree { elements, by_id }
}

fn attr_state(element: &ElementRecord, selector: &sm::CssAttributeSelector) -> Tri {
    let name = selector.name.to_ascii_lowercase();
    if element.unknown_attrs.contains(&name) {
        return Tri::Maybe;
    }
    let Some(actual) = element.attrs.get(&name) else {
        return if element.attrs_open {
            Tri::Maybe
        } else {
            Tri::No
        };
    };
    let Some(operator) = selector.operator else {
        return Tri::Yes;
    };
    let expected = selector.value.as_deref().unwrap_or("");
    let (actual_text, expected_text) = if selector.case_insensitive {
        (actual.to_ascii_lowercase(), expected.to_ascii_lowercase())
    } else {
        (actual.clone(), expected.to_owned())
    };
    let matched = match operator {
        sm::CssAttributeOperator::Equals => actual_text == expected_text,
        sm::CssAttributeOperator::Includes => {
            !expected_text.is_empty()
                && actual_text
                    .split_ascii_whitespace()
                    .any(|part| part == expected_text)
        }
        sm::CssAttributeOperator::DashMatch => {
            actual_text == expected_text
                || actual_text
                    .strip_prefix(&expected_text)
                    .is_some_and(|rest| rest.starts_with('-'))
        }
        sm::CssAttributeOperator::Prefix => {
            !expected_text.is_empty() && actual_text.starts_with(&expected_text)
        }
        sm::CssAttributeOperator::Suffix => {
            !expected_text.is_empty() && actual_text.ends_with(&expected_text)
        }
        sm::CssAttributeOperator::Substring => {
            !expected_text.is_empty() && actual_text.contains(&expected_text)
        }
    };
    if matched { Tri::Yes } else { Tri::No }
}

fn sibling_position(tree: &ElementTree, index: usize, of_type: bool) -> Option<(usize, usize)> {
    let element = tree.element(index);
    let parent = element.parent?;
    let siblings = &tree.element(parent).children;
    let tag = &element.tag;
    let filtered: Vec<usize> = siblings
        .iter()
        .copied()
        .filter(|sibling| !of_type || &tree.element(*sibling).tag == tag)
        .collect();
    let position = filtered.iter().position(|sibling| *sibling == index)? + 1;
    Some((position, filtered.len()))
}

fn nth_matches(position: usize, count: usize, argument: &str, last: bool) -> Option<bool> {
    let position = if last {
        count.checked_add(1)?.checked_sub(position)?
    } else {
        position
    };
    let compact = argument
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if compact == "odd" {
        return Some(position % 2 == 1);
    }
    if compact == "even" {
        return Some(position % 2 == 0);
    }
    if let Ok(exact) = compact.parse::<isize>() {
        return Some(exact > 0 && position as isize == exact);
    }
    let (a_part, b_part) = compact.split_once('n')?;
    let a = match a_part {
        "" | "+" => 1isize,
        "-" => -1isize,
        value => value.parse().ok()?,
    };
    let b = if b_part.is_empty() {
        0isize
    } else {
        b_part.parse().ok()?
    };
    if a == 0 {
        return Some(b > 0 && position as isize == b);
    }
    let delta = position as isize - b;
    Some(delta % a == 0 && delta / a >= 0)
}

fn match_pseudo(
    pseudo: &sm::CssPseudoClass,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if pseudo.element {
        return Tri::No;
    }
    let element = tree.element(index);
    match pseudo.name.as_str() {
        "hover" | "active" | "focus" | "focus-visible" | "focus-within" | "target" | "visited"
        | "link" => Tri::No,
        "root" => {
            if element.tag == "html" && element.parent.is_none() {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        "empty" => element.empty,
        "first-child" | "last-child" | "only-child" | "first-of-type" | "last-of-type"
        | "only-of-type" => {
            if element.positional_unknown {
                return Tri::Maybe;
            }
            let of_type = pseudo.name.ends_with("of-type");
            let Some((position, count)) = sibling_position(tree, index, of_type) else {
                return Tri::No;
            };
            let matched = match pseudo.name.as_str() {
                "first-child" | "first-of-type" => position == 1,
                "last-child" | "last-of-type" => position == count,
                _ => count == 1,
            };
            if matched { Tri::Yes } else { Tri::No }
        }
        "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
            if element.positional_unknown {
                return Tri::Maybe;
            }
            let Some(argument) = pseudo.argument.as_deref() else {
                return Tri::Maybe;
            };
            let of_type = pseudo.name.contains("of-type");
            let last = pseudo.name.starts_with("nth-last");
            let Some((position, count)) = sibling_position(tree, index, of_type) else {
                return Tri::No;
            };
            match nth_matches(position, count, argument, last) {
                Some(true) => Tri::Yes,
                Some(false) => Tri::No,
                None => Tri::Maybe,
            }
        }
        "disabled" | "enabled" => {
            let disabled = attr_state(
                element,
                &sm::CssAttributeSelector {
                    name: "disabled".into(),
                    operator: None,
                    value: None,
                    case_insensitive: false,
                },
            );
            let supported = matches!(
                element.tag.as_str(),
                "button" | "input" | "select" | "textarea" | "option" | "optgroup" | "fieldset"
            );
            let state = if supported { disabled } else { Tri::No };
            if pseudo.name == "disabled" {
                state
            } else {
                state.not()
            }
        }
        "checked" => attr_state(
            element,
            &sm::CssAttributeSelector {
                name: "checked".into(),
                operator: None,
                value: None,
                case_insensitive: false,
            },
        ),
        "is" | "where" => pseudo.selectors.iter().fold(Tri::No, |state, selector| {
            state.or(match_complex(selector, tree, index, depth + 1))
        }),
        "not" => pseudo
            .selectors
            .iter()
            .fold(Tri::No, |state, selector| {
                state.or(match_complex(selector, tree, index, depth + 1))
            })
            .not(),
        "has" => Tri::Maybe,
        _ => Tri::Maybe,
    }
}

fn match_compound(
    compound: &sm::CssSelectorCompound,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if depth > 24 {
        return Tri::Maybe;
    }
    let element = tree.element(index);
    let mut result = Tri::Yes;
    if let Some(tag) = &compound.tag {
        result = result.and(if &element.tag == tag {
            Tri::Yes
        } else {
            Tri::No
        });
    }
    for class in &compound.classes {
        result = result.and(element.classes.contains(class));
    }
    for id in &compound.ids {
        result = result.and(attr_state(
            element,
            &sm::CssAttributeSelector {
                name: "id".into(),
                operator: Some(sm::CssAttributeOperator::Equals),
                value: Some(id.clone()),
                case_insensitive: false,
            },
        ));
    }
    for attribute in &compound.attributes {
        result = result.and(attr_state(element, attribute));
    }
    for pseudo in &compound.pseudo_classes {
        result = result.and(match_pseudo(pseudo, tree, index, depth + 1));
    }
    result
}

fn previous_sibling(tree: &ElementTree, index: usize) -> Option<usize> {
    let element = tree.element(index);
    let parent = element.parent?;
    let siblings = &tree.element(parent).children;
    siblings
        .iter()
        .position(|sibling| *sibling == index)
        .and_then(|position| position.checked_sub(1))
        .map(|position| siblings[position])
}

fn match_complex(
    selector: &sm::CssSelectorAst,
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if depth > 24 || selector.parse_error || selector.compounds.is_empty() {
        return Tri::Maybe;
    }
    fn rec(
        selector: &sm::CssSelectorAst,
        tree: &ElementTree,
        compound_index: usize,
        element_index: usize,
        depth: usize,
    ) -> Tri {
        let own = match_compound(
            &selector.compounds[compound_index],
            tree,
            element_index,
            depth + 1,
        );
        if own == Tri::No {
            return Tri::No;
        }
        if compound_index == 0 {
            return own;
        }
        let combinator = selector.combinators[compound_index - 1];
        let rest = match combinator {
            sm::CssCombinator::Child => tree
                .element(element_index)
                .parent
                .map(|parent| {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        tree,
                        parent,
                        depth + 1,
                    );
                    if left == Tri::No {
                        Tri::No
                    } else {
                        left.and(rec(selector, tree, compound_index - 1, parent, depth + 1))
                    }
                })
                .unwrap_or(Tri::No),
            sm::CssCombinator::Descendant => {
                let mut out = Tri::No;
                for ancestor in tree.ancestors(element_index) {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        tree,
                        ancestor,
                        depth + 1,
                    );
                    if left != Tri::No {
                        out = out.or(left.and(rec(
                            selector,
                            tree,
                            compound_index - 1,
                            ancestor,
                            depth + 1,
                        )));
                        if out == Tri::Yes {
                            break;
                        }
                    }
                }
                out
            }
            sm::CssCombinator::AdjacentSibling => {
                if let Some(previous) = previous_sibling(tree, element_index) {
                    let left = match_compound(
                        &selector.compounds[compound_index - 1],
                        tree,
                        previous,
                        depth + 1,
                    );
                    if left == Tri::No {
                        Tri::No
                    } else {
                        left.and(rec(selector, tree, compound_index - 1, previous, depth + 1))
                    }
                } else if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else {
                    Tri::No
                }
            }
            sm::CssCombinator::GeneralSibling => {
                if tree.element(element_index).positional_unknown {
                    Tri::Maybe
                } else {
                    let mut out = Tri::No;
                    let mut current = previous_sibling(tree, element_index);
                    while let Some(previous) = current {
                        let left = match_compound(
                            &selector.compounds[compound_index - 1],
                            tree,
                            previous,
                            depth + 1,
                        );
                        if left != Tri::No {
                            out = out.or(left.and(rec(
                                selector,
                                tree,
                                compound_index - 1,
                                previous,
                                depth + 1,
                            )));
                            if out == Tri::Yes {
                                break;
                            }
                        }
                        current = previous_sibling(tree, previous);
                    }
                    out
                }
            }
        };
        own.and(rest)
    }
    rec(selector, tree, selector.compounds.len() - 1, index, depth)
}

fn length_px(length: &sm::Length, initial_font_size: f64) -> Option<f64> {
    match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp => Some(length.value),
        sm::LengthUnit::Rem | sm::LengthUnit::Em => Some(length.value * initial_font_size),
        _ => None,
    }
}

fn width_query_state(
    query: &str,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> Option<Tri> {
    let compact = query
        .chars()
        .filter(|character| !character.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    let (negated, compact) = if let Some(rest) = compact.strip_prefix("notalland") {
        (true, rest)
    } else if let Some(rest) = compact.strip_prefix("alland") {
        (false, rest)
    } else {
        (false, compact.as_str())
    };
    let inner = compact.strip_prefix("(width")?.strip_suffix(')')?;
    let (operator, value_text) = if let Some(rest) = inner.strip_prefix(">=") {
        (">=", rest)
    } else if let Some(rest) = inner.strip_prefix("<=") {
        ("<=", rest)
    } else if let Some(rest) = inner.strip_prefix('>') {
        (">", rest)
    } else if let Some(rest) = inner.strip_prefix('<') {
        ("<", rest)
    } else {
        return None;
    };
    let unit = if value_text.ends_with("rem") {
        sm::LengthUnit::Rem
    } else if value_text.ends_with("em") {
        sm::LengthUnit::Em
    } else if value_text.ends_with("px") {
        sm::LengthUnit::Px
    } else {
        return None;
    };
    let digits = value_text
        .trim_end_matches("rem")
        .trim_end_matches("em")
        .trim_end_matches("px");
    let value = digits.parse::<f64>().ok()?;
    let length = sm::Length { value, unit };
    let px = length_px(&length, initial_font_size)?;
    let mut state = if let Some(viewport) = viewport {
        let matched = match operator {
            ">=" => viewport.width >= px,
            "<=" => viewport.width <= px,
            ">" => viewport.width > px,
            _ => viewport.width < px,
        };
        if matched { Tri::Yes } else { Tri::No }
    } else {
        Tri::Maybe
    };
    if negated {
        state = state.not();
    }
    Some(state)
}

fn media_state(
    condition: &sm::BuiltCssMediaCondition,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    let mut state = Tri::Yes;
    let mut reasons = Vec::new();
    let initial_font_size = viewport
        .map(|viewport| viewport.initial_font_size)
        .unwrap_or(16.0);
    let parsed_width = width_query_state(&condition.query, viewport, initial_font_size);
    if let Some(width_state) = parsed_width {
        state = state.and(width_state);
    } else {
        if let Some(min) = &condition.min_width {
            if let Some(viewport) = viewport {
                match length_px(min, viewport.initial_font_size) {
                    Some(px) => {
                        state = state.and(if viewport.width >= px {
                            Tri::Yes
                        } else {
                            Tri::No
                        })
                    }
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media min-width unit is not compile-time evidence".into());
                    }
                }
            } else {
                state = state.and(Tri::Maybe);
                reasons.push("viewport width is not available".into());
            }
        }
        if let Some(max) = &condition.max_width {
            if let Some(viewport) = viewport {
                match length_px(max, viewport.initial_font_size) {
                    Some(px) => {
                        state = state.and(if viewport.width <= px {
                            Tri::Yes
                        } else {
                            Tri::No
                        })
                    }
                    None => {
                        state = state.and(Tri::Maybe);
                        reasons.push("media max-width unit is not compile-time evidence".into());
                    }
                }
            } else {
                state = state.and(Tri::Maybe);
                reasons.push("viewport width is not available".into());
            }
        }
    }
    if let Some(expected) = condition.color_scheme {
        match color_scheme {
            Some(actual) => {
                state = state.and(if actual == expected {
                    Tri::Yes
                } else {
                    Tri::No
                })
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("document colour scheme is unproven".into());
            }
        }
    }
    let logic_evidence = format!("media-logic:{}", condition.query);
    let unsupported: Vec<_> = condition
        .unsupported
        .iter()
        .filter(|item| !(parsed_width.is_some() && **item == logic_evidence))
        .cloned()
        .collect();
    if !unsupported.is_empty() {
        state = if state == Tri::No {
            Tri::Maybe
        } else {
            state.and(Tri::Maybe)
        };
        reasons.push(format!(
            "unsupported media evidence: {}",
            unsupported.join(", ")
        ));
    }
    (state, reasons)
}

fn layer_rank(table: &sm::BuiltCssCascade, layer: Option<&str>, important: bool) -> i64 {
    let count = table.layers.len() as i64;
    let position = layer
        .and_then(|name| table.layers.iter().position(|layer| layer.name == name))
        .map(|position| position as i64);
    if important {
        const BASE: i64 = 1_000_000;
        match position {
            Some(position) => BASE - (position + 1),
            None => BASE - (count + 1),
        }
    } else {
        match position {
            Some(position) => position + 1,
            None => count + 1,
        }
    }
}

type Rank = (bool, i64, [u32; 3], u32, usize);

#[derive(Clone)]
struct Contribution<'a> {
    value: sm::StyleValue,
    from: &'a sm::StyleSource,
    declaration_index: usize,
    important: bool,
}

fn contribution<'a>(
    rule: &'a sm::BuiltCssRule,
    css_property: &str,
    shorthand_alias: Option<&str>,
) -> Option<Contribution<'a>> {
    let mut best: Option<Contribution<'a>> = None;
    for (declaration_index, declaration) in rule.declarations.iter().enumerate() {
        let direct = declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == css_property)
            .or_else(|| {
                shorthand_alias.and_then(|alias| {
                    declaration
                        .longhands
                        .iter()
                        .find(|longhand| longhand.css_property == alias)
                })
            });
        let reset = declaration
            .omitted_longhand_resets
            .iter()
            .find(|longhand| longhand.css_property == css_property);
        let selected = match (direct, reset) {
            (Some(longhand), _) => Some(longhand.value.clone()),
            (None, Some(longhand)) => Some(longhand.value.clone()),
            (None, None) => None,
        };
        // CSS's background shorthand participates in background-color even when the
        // shorthand cannot be decomposed locally. The opaque text remains unresolved:
        // it is evidence that the cascade participant exists, never a guessed color.
        let selected = selected.or_else(|| {
            if declaration.css_property == "background" && css_property == "background-color" {
                declaration
                    .longhands
                    .iter()
                    .find(|longhand| longhand.css_property == "background")
                    .map(|longhand| longhand.value.clone())
                    .or(Some(sm::StyleValue::Unresolved {
                        text: declaration.from.text.clone(),
                        reason: "Cannot decompose CSS shorthand locally".into(),
                        refinement: None,
                    }))
            } else {
                None
            }
        });
        if let Some(value) = selected {
            let candidate = Contribution {
                value,
                from: &declaration.from,
                declaration_index,
                important: declaration.important,
            };
            if best
                .as_ref()
                .is_none_or(|old| candidate.declaration_index >= old.declaration_index)
            {
                best = Some(candidate);
            }
        }
    }
    best
}

fn rule_state(
    rule: &sm::BuiltCssRule,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    let mut state = match_complex(&rule.selector_ast, tree, element, 0);
    let mut reasons = Vec::new();
    if rule.selector_ast.parse_error {
        reasons.push("unsupported selector syntax".into());
    }
    if state == Tri::Maybe {
        let record = tree.element(element);
        if matches!(record.classes, ClassEvidence::PartiallyKnown(_)) {
            reasons.push("element class list is not fully proven".into());
        }
        if record.attrs_open {
            reasons.push("element attributes are not fully proven".into());
        }
    }
    for condition in &rule.when {
        let (media, media_reasons) = media_state(condition, viewport, color_scheme);
        state = state.and(media);
        reasons.extend(media_reasons);
    }
    let unsupported_limits: Vec<_> = rule
        .match_limits
        .iter()
        .filter(|limit| !limit.starts_with("pseudo-element:"))
        .cloned()
        .collect();
    if !unsupported_limits.is_empty() {
        state = state.and(Tri::Maybe);
        reasons.push(format!(
            "unsupported selector or at-rule evidence: {}",
            unsupported_limits.join(", ")
        ));
    }
    reasons.sort();
    reasons.dedup();
    (state, reasons)
}

fn rank(
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
    contribution: &Contribution<'_>,
) -> Rank {
    (
        contribution.important,
        layer_rank(table, rule.layer.as_deref(), contribution.important),
        rule.specificity,
        rule.source_order,
        contribution.declaration_index,
    )
}

enum Decision {
    Winner {
        value: sm::StyleValue,
        from: sm::StyleSource,
        rule_id: String,
    },
    Absent,
    Unresolved {
        reason: String,
        reasons: Vec<String>,
    },
}

fn uniform_shorthand_parts(css_property: &str) -> Option<Vec<String>> {
    let sides = ["top", "right", "bottom", "left"];
    match css_property {
        "gap" => Some(vec!["row-gap".into(), "column-gap".into()]),
        "border-width" | "border-style" | "border-color" => {
            let part = css_property.strip_prefix("border-")?;
            Some(
                sides
                    .iter()
                    .map(|side| format!("border-{side}-{part}"))
                    .collect(),
            )
        }
        "border-radius" => Some(
            ["top-left", "top-right", "bottom-right", "bottom-left"]
                .iter()
                .map(|corner| format!("border-{corner}-radius"))
                .collect(),
        ),
        _ => None,
    }
}

fn decide_simple(
    table: &sm::BuiltCssCascade,
    set: &sm::BuiltCssCandidateSet,
    css_property: &str,
    shorthand_alias: Option<&str>,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    let rules: BTreeMap<_, _> = table
        .rules
        .iter()
        .map(|rule| (rule.id.as_str(), rule))
        .collect();
    struct Candidate<'a> {
        state: Tri,
        reasons: Vec<String>,
        rank: Rank,
        rule_id: String,
        contribution: Contribution<'a>,
    }
    let mut candidates = Vec::new();
    for rule_id in &set.rule_ids {
        let Some(rule) = rules.get(rule_id.as_str()) else {
            return Decision::Unresolved {
                reason: format!("candidate rule {rule_id} is missing from the cascade table"),
                reasons: vec![format!(
                    "candidate rule {rule_id} is missing from the cascade table"
                )],
            };
        };
        let Some(contribution) = contribution(rule, css_property, shorthand_alias) else {
            continue;
        };
        let (state, reasons) = rule_state(rule, tree, element, viewport, color_scheme);
        if state == Tri::No {
            continue;
        }
        candidates.push(Candidate {
            state,
            reasons,
            rank: rank(table, rule, &contribution),
            rule_id: rule.id.clone(),
            contribution,
        });
    }
    if candidates.is_empty() {
        return Decision::Absent;
    }
    let exact: Vec<_> = candidates
        .iter()
        .filter(|candidate| candidate.state == Tri::Yes)
        .collect();
    let best_exact = exact.iter().map(|candidate| candidate.rank).max();
    let mut challenging: Vec<_> = candidates
        .iter()
        .filter(|candidate| {
            candidate.state == Tri::Maybe && best_exact.is_none_or(|best| candidate.rank >= best)
        })
        .collect();
    challenging.sort_by_key(|candidate| candidate.rank);
    if !challenging.is_empty() {
        let mut reasons = challenging
            .iter()
            .flat_map(|candidate| candidate.reasons.iter().cloned())
            .collect::<Vec<_>>();
        if reasons.is_empty() {
            reasons.push("an equally or higher ranked candidate remains uncertain".into());
        }
        reasons.sort();
        reasons.dedup();
        return Decision::Unresolved {
            reason: reasons[0].clone(),
            reasons,
        };
    }
    if exact.is_empty() {
        return Decision::Absent;
    }
    let best = best_exact.expect("exact candidates have a best rank");
    let winners: Vec<_> = exact
        .iter()
        .filter(|candidate| candidate.rank == best)
        .collect();
    let first = winners[0];
    if winners
        .iter()
        .any(|candidate| candidate.contribution.value != first.contribution.value)
    {
        let reason = "multiple equally ranked built-CSS declarations remain tied".to_owned();
        return Decision::Unresolved {
            reason: reason.clone(),
            reasons: vec![reason],
        };
    }
    Decision::Winner {
        value: first.contribution.value.clone(),
        from: first.contribution.from.clone(),
        rule_id: first.rule_id.clone(),
    }
}

fn unresolved_decision(reason: String, reasons: Vec<String>) -> Decision {
    Decision::Unresolved { reason, reasons }
}

fn decide_declaration(
    table: &sm::BuiltCssCascade,
    property: sm::StyleProperty,
    reference: &sm::BuiltCssCascadeReference,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    if reference.css_property.contains("-inline-")
        || reference.css_property.contains("-block-")
        || reference.css_property.starts_with("inset-inline")
        || reference.css_property.starts_with("inset-block")
    {
        let reason = "logical and physical built-CSS property mapping is not available".to_owned();
        return unresolved_decision(reason.clone(), vec![reason]);
    }
    let Some(set) = table
        .candidate_sets
        .iter()
        .find(|set| set.id == reference.candidate_set_id)
    else {
        return unresolved_decision(
            "candidate set is missing from the built-CSS cascade table".into(),
            vec!["candidate set is missing from the built-CSS cascade table".into()],
        );
    };
    let decision = if let Some(parts) = uniform_shorthand_parts(&reference.css_property) {
        let mut outcomes = Vec::new();
        for part in &parts {
            outcomes.push(decide_simple(
                table,
                set,
                part,
                Some(&reference.css_property),
                tree,
                element,
                viewport,
                color_scheme,
            ));
        }
        let mut winners = Vec::new();
        let mut absent = 0usize;
        let mut unresolved = Vec::new();
        for outcome in outcomes {
            match outcome {
                Decision::Winner {
                    value,
                    from,
                    rule_id,
                } => winners.push((value, from, rule_id)),
                Decision::Absent => absent += 1,
                Decision::Unresolved { reasons, .. } => unresolved.extend(reasons),
            }
        }
        if !unresolved.is_empty() {
            unresolved.sort();
            unresolved.dedup();
            unresolved_decision(unresolved[0].clone(), unresolved)
        } else if absent == parts.len() {
            Decision::Absent
        } else if absent > 0 {
            let reason = "constituent longhands do not all have proven cascade values".to_owned();
            unresolved_decision(reason.clone(), vec![reason])
        } else if winners.len() == parts.len() {
            let first = winners[0].clone();
            if winners.iter().any(|(value, _, _)| *value != first.0) {
                let reason = "constituent longhands resolve to different values".to_owned();
                unresolved_decision(reason.clone(), vec![reason])
            } else {
                Decision::Winner {
                    value: first.0,
                    from: first.1,
                    rule_id: first.2,
                }
            }
        } else {
            Decision::Absent
        }
    } else {
        decide_simple(
            table,
            set,
            &reference.css_property,
            None,
            tree,
            element,
            viewport,
            color_scheme,
        )
    };
    if let Decision::Winner { value, .. } = &decision
        && !accepts_style_value(property, value)
    {
        let reason =
            "the winning built-CSS value is not representable for the model property".to_owned();
        return unresolved_decision(reason.clone(), vec![reason]);
    }
    decision
}

fn collect_decisions(
    node: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    decisions: &mut BTreeMap<String, Vec<(usize, sm::StyleProperty, String, Decision)>>,
    rows: &mut Vec<BuiltCssCascadeRowReport>,
    counts: &mut (u64, u64, u64),
    residue: &mut BTreeMap<String, u64>,
) {
    if let sm::Node::Element(element) = node {
        if let Some(element_index) = tree.by_id.get(&element.id).copied() {
            let mut node_decisions = Vec::new();
            for (style_index, declaration) in element.style.iter().enumerate() {
                let Some(reference) = &declaration.cascade else {
                    continue;
                };
                if !matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == CASCADE_REASON)
                {
                    continue;
                }
                let decision = decide_declaration(
                    table,
                    declaration.property,
                    reference,
                    tree,
                    element_index,
                    viewport,
                    color_scheme,
                );
                let (outcome, rule_id, reasons) = match &decision {
                    Decision::Winner { rule_id, .. } => {
                        counts.0 += 1;
                        ("winner", Some(rule_id.clone()), Vec::new())
                    }
                    Decision::Absent => {
                        counts.1 += 1;
                        ("absent", None, Vec::new())
                    }
                    Decision::Unresolved { reason, reasons } => {
                        counts.2 += 1;
                        *residue.entry(reason.clone()).or_insert(0) += 1;
                        ("unresolved", None, reasons.clone())
                    }
                };
                rows.push(BuiltCssCascadeRowReport {
                    node_id: element.id.clone(),
                    property: declaration.property,
                    css_property: reference.css_property.clone(),
                    outcome,
                    rule_id,
                    reasons,
                });
                node_decisions.push((
                    style_index,
                    declaration.property,
                    reference.css_property.clone(),
                    decision,
                ));
            }
            if !node_decisions.is_empty() {
                decisions.insert(element.id.clone(), node_decisions);
            }
        }
    }
    for child in node.children() {
        collect_decisions(
            child,
            table,
            tree,
            viewport,
            color_scheme,
            decisions,
            rows,
            counts,
            residue,
        );
    }
}

fn apply_decisions(
    node: &mut sm::Node,
    decisions: &BTreeMap<String, Vec<(usize, sm::StyleProperty, String, Decision)>>,
) {
    match node {
        sm::Node::Element(element) => {
            if let Some(items) = decisions.get(&element.id) {
                let mut removals = BTreeSet::new();
                let mut replacements = BTreeMap::new();
                for (index, _, _, decision) in items {
                    match decision {
                        Decision::Winner { value, from, .. } => {
                            replacements.insert(*index, (value.clone(), from.clone()));
                        }
                        Decision::Absent => {
                            removals.insert(*index);
                        }
                        Decision::Unresolved { .. } => {}
                    }
                }
                for (index, (value, from)) in replacements {
                    if let Some(declaration) = element.style.get_mut(index) {
                        declaration.value = value;
                        declaration.from = from;
                        declaration.cascade = None;
                    }
                }
                for index in removals.into_iter().rev() {
                    if index < element.style.len() {
                        element.style.remove(index);
                    }
                }
            }
            for child in &mut element.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    apply_decisions(child, decisions);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                apply_decisions(child, decisions);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

pub(crate) fn decide_built_css_cascade(
    root: &mut sm::Node,
    source_model: &sm::SourceModel,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    dom_attrs_closed: &BTreeMap<String, bool>,
) -> BuiltCssCascadeReport {
    let mut report = BuiltCssCascadeReport::default();
    let Some(table) = &source_model.built_css_cascade else {
        return report;
    };
    let source_index = index_source_nodes(source_model);
    let tree = build_tree(root, &source_index, color_scheme, dom_attrs_closed);
    let mut decisions = BTreeMap::new();
    let mut counts = (0, 0, 0);
    let mut residue = BTreeMap::new();
    collect_decisions(
        root,
        table,
        &tree,
        viewport,
        color_scheme,
        &mut decisions,
        &mut report.rows,
        &mut counts,
        &mut residue,
    );
    apply_decisions(root, &decisions);
    report.decided_winner = counts.0;
    report.decided_absent = counts.1;
    report.still_unresolved = counts.2;
    report.still_unresolved_by_reason = residue;
    report
}
