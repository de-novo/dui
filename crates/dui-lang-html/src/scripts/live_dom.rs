//! Owns the document's attributes and text while its scripts run, and querying them.

use super::{
    facts::TextFact,
    selectors::{Tri, parse_simple_compound, selector_compounds, split_selector_list},
    value::{Host, V, js_string_value, truthiness},
};
use crate::dom::Dom;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum AttrRuntime {
    Present(String),
    Unknown(String),
    Absent,
}

impl AttrRuntime {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Present(text) => Some(text),
            Self::Unknown(_) | Self::Absent => None,
        }
    }
}

pub(super) struct LiveDom<'a> {
    pub(super) dom: &'a Dom,
    parents: BTreeMap<usize, usize>,
    pub(super) attrs: BTreeMap<usize, BTreeMap<String, AttrRuntime>>,
    /// Text that scripts replaced.
    pub(super) text: BTreeMap<usize, TextFact>,
    initial_text: BTreeMap<usize, String>,
    /// The source offset parsing has reached. Later elements do not exist yet.
    pub(super) cutoff: usize,
}

impl<'a> LiveDom<'a> {
    pub(super) fn new(dom: &'a Dom) -> Self {
        let mut parents = BTreeMap::new();
        let mut attrs = BTreeMap::new();
        let mut text = BTreeMap::new();
        for (index, node) in dom.nodes.iter().enumerate() {
            for child in &node.children {
                parents.insert(*child, index);
            }
            if node.tag.is_some() {
                attrs.insert(index, initial_attrs(dom, index));
                text.insert(index, initial_text(dom, index));
            }
        }
        Self {
            dom,
            parents,
            attrs,
            text: BTreeMap::new(),
            initial_text: text,
            cutoff: usize::MAX,
        }
    }

    pub(super) fn parent(&self, index: usize) -> Option<usize> {
        self.parents.get(&index).copied()
    }

    /// Finds the first element with a tag, whether or not parsing has reached it.
    pub(super) fn first_tag(&self, tag: &str) -> V<'a> {
        self.dom
            .nodes
            .iter()
            .position(|node| node.tag.as_deref() == Some(tag))
            .map(V::Element)
            .unwrap_or(V::Null)
    }

    fn attr(&self, index: usize, name: &str) -> Option<&AttrRuntime> {
        self.attrs
            .get(&index)
            .and_then(|attrs| attrs.get(&name.to_ascii_lowercase()))
    }

    /// Reads an attribute as a string, or as `absent` when the element has none.
    pub(super) fn attr_value(&self, index: usize, name: &str, absent: V<'a>) -> V<'a> {
        self.attr_with(index, name, absent, |text| V::String(text.to_owned()))
    }

    fn attr_with(
        &self,
        index: usize,
        name: &str,
        absent: V<'a>,
        read: impl FnOnce(&str) -> V<'a>,
    ) -> V<'a> {
        match self.attr(index, name) {
            Some(AttrRuntime::Present(text)) => read(text),
            Some(AttrRuntime::Unknown(reason)) => V::unknown(reason.clone()),
            Some(AttrRuntime::Absent) | None => absent,
        }
    }

    pub(super) fn set_attr(&mut self, index: usize, name: &str, value: AttrRuntime) {
        self.attrs
            .entry(index)
            .or_default()
            .insert(name.to_ascii_lowercase(), value);
    }

    fn element_text(&self, index: usize) -> String {
        if let Some(text) = self.text.get(&index) {
            return match text {
                TextFact::Value(value) => value.clone(),
                TextFact::Unknown(_) => return String::new(),
            };
        }
        self.initial_text.get(&index).cloned().unwrap_or_default()
    }

    fn set_text(&mut self, index: usize, value: V<'a>, reason: String) {
        let fact = match js_string_value(&value) {
            Some(text) if !value.is_unknown() => TextFact::Value(text),
            _ => TextFact::Unknown(reason),
        };
        self.text.insert(index, fact);
    }

    fn visible_element(&self, index: usize) -> bool {
        self.dom.nodes[index].tag.is_some()
            && self.dom.nodes[index].location.start < self.cutoff as u32
    }

    fn compound_match(&self, index: usize, compound: &str) -> Tri {
        let Some(compound) = parse_simple_compound(compound) else {
            return Tri::Maybe;
        };
        let node = &self.dom.nodes[index];
        if let Some(tag) = compound.tag
            && node.tag.as_deref() != Some(tag.as_str())
        {
            return Tri::No;
        }
        let mut result = Tri::Yes;
        if let Some(id) = compound.id {
            result = result.and(match self.attr(index, "id") {
                Some(AttrRuntime::Present(actual)) if *actual == id => Tri::Yes,
                Some(AttrRuntime::Unknown(_)) => Tri::Maybe,
                _ => Tri::No,
            });
        }
        for class in compound.classes {
            result = result.and(match self.attr(index, "class") {
                Some(AttrRuntime::Present(actual)) => {
                    if actual.split_ascii_whitespace().any(|part| part == class) {
                        Tri::Yes
                    } else {
                        Tri::No
                    }
                }
                Some(AttrRuntime::Unknown(_)) => Tri::Maybe,
                _ => Tri::No,
            });
        }
        for (name, expected) in compound.attrs {
            result = result.and(match (self.attr(index, &name), expected) {
                (Some(AttrRuntime::Present(_)), None) => Tri::Yes,
                (Some(AttrRuntime::Present(actual)), Some(expected)) if *actual == expected => {
                    Tri::Yes
                }
                (Some(AttrRuntime::Unknown(_)), _) => Tri::Maybe,
                (Some(AttrRuntime::Present(_)), Some(_))
                | (Some(AttrRuntime::Absent), _)
                | (None, _) => Tri::No,
            });
        }
        result
    }

    fn selector_match_one(&self, index: usize, selector: &str) -> Tri {
        let Some(compounds) = selector_compounds(selector) else {
            return Tri::Maybe;
        };
        let Some((subject, _)) = compounds.last().cloned() else {
            return Tri::Maybe;
        };
        let mut result = self.compound_match(index, &subject);
        if result == Tri::No || compounds.len() == 1 {
            return result;
        }
        let mut current = self.parent(index);
        for (compound, child_combinator) in compounds.iter().rev().skip(1) {
            let mut found = Tri::No;
            while let Some(ancestor) = current {
                let state = self.compound_match(ancestor, compound);
                if state != Tri::No {
                    found = found.and(state);
                    if state == Tri::Yes {
                        current = self.parent(ancestor);
                        break;
                    }
                }
                if *child_combinator {
                    break;
                }
                current = self.parent(ancestor);
            }
            result = result.and(found);
            if result == Tri::No {
                return result;
            }
        }
        result
    }

    pub(super) fn selector_match(&self, index: usize, selector: &str) -> Tri {
        let parts = split_selector_list(selector);
        if parts.is_empty() {
            return Tri::Maybe;
        }
        let mut any_yes = false;
        let mut any_maybe = false;
        for part in parts {
            match self.selector_match_one(index, &part) {
                Tri::Yes => any_yes = true,
                Tri::Maybe => any_maybe = true,
                Tri::No => {}
            }
        }
        if any_yes {
            Tri::Yes
        } else if any_maybe {
            Tri::Maybe
        } else {
            Tri::No
        }
    }

    pub(super) fn query_all(&self, selector: &str, root: Option<usize>) -> V<'a> {
        let mut out = Vec::new();
        let mut uncertain = false;
        let candidates: Vec<usize> = match root {
            Some(root) => {
                let mut values = Vec::new();
                push_descendants(self.dom, root, &mut values);
                values
            }
            None => (0..self.dom.nodes.len()).collect(),
        };
        for index in candidates {
            if !self.visible_element(index) {
                continue;
            }
            match self.selector_match(index, selector) {
                Tri::Yes => out.push(index),
                Tri::Maybe => uncertain = true,
                Tri::No => {}
            }
        }
        if uncertain {
            V::unknown(format!(
                "selector `{selector}` depends on unproven DOM state"
            ))
        } else {
            V::ElementList(out)
        }
    }

    pub(super) fn query_one(&self, selector: &str, root: Option<usize>) -> V<'a> {
        match self.query_all(selector, root) {
            V::ElementList(items) => items.first().copied().map(V::Element).unwrap_or(V::Null),
            other => other,
        }
    }

    pub(super) fn get_element_by_id(&self, id: &str) -> V<'a> {
        let mut uncertain = false;
        for index in 0..self.dom.nodes.len() {
            if !self.visible_element(index) || self.dom.nodes[index].tag.is_none() {
                continue;
            }
            match self.attr(index, "id") {
                Some(AttrRuntime::Present(actual)) if actual == id => return V::Element(index),
                Some(AttrRuntime::Unknown(_)) => uncertain = true,
                _ => {}
            }
        }
        if uncertain {
            V::unknown("element id is unproven")
        } else {
            V::Null
        }
    }

    pub(super) fn element_property(&self, index: usize, property: &str) -> V<'a> {
        let empty = || V::String(String::new());
        match property {
            "textContent" => V::String(self.element_text(index)),
            "dataset" => V::Host(Host::Dataset(index)),
            "classList" => V::Host(Host::ClassList(index)),
            "className" => self.attr_value(index, "class", empty()),
            "href" => self.attr_with(index, "href", empty(), |text| {
                if url::Url::parse(text).is_ok() {
                    V::String(text.to_owned())
                } else {
                    // HTMLHyperlinkElementUtils.href resolves relative URLs against
                    // document.baseURI; keep the relative reference so `new URL(link.href)`
                    // can prove RFC 3986 §5.2.2 query/hash parts while base-dependent parts
                    // stay unresolved.
                    V::Host(Host::DocumentResolvedUrl(text.to_owned()))
                }
            }),
            "lang" | "alt" | "src" | "id" | "title" | "type" => {
                self.attr_value(index, property, empty())
            }
            "tabIndex" => self.attr_with(
                index,
                "tabindex",
                V::unknown("default tabIndex depends on element focusability"),
                |text| {
                    text.trim()
                        .parse::<i64>()
                        .map(|value| V::Number(value as f64))
                        .unwrap_or_else(|_| V::unknown("non-numeric tabindex attribute"))
                },
            ),
            "value" => self.element_value(index),
            "hash" => self.attr_with(index, "href", empty(), |href| {
                V::String(
                    href.split_once('#')
                        .map(|(_, hash)| format!("#{hash}"))
                        .unwrap_or_default(),
                )
            }),
            "open" => V::Bool(matches!(
                self.attr(index, "open"),
                Some(AttrRuntime::Present(_))
            )),
            _ => V::unknown(format!("unsupported element property {property}")),
        }
    }

    fn element_value(&self, index: usize) -> V<'a> {
        if let Some(value) = self.attr(index, "value").and_then(|value| value.text()) {
            return V::String(value.to_owned());
        }
        let node = &self.dom.nodes[index];
        if node.tag.as_deref() != Some("select") {
            return V::String(String::new());
        }
        let options = || {
            node.children
                .iter()
                .copied()
                .filter(|child| self.dom.nodes[*child].tag.as_deref() == Some("option"))
        };
        let selected = options()
            .find(|option| {
                matches!(
                    self.attr(*option, "selected"),
                    Some(AttrRuntime::Present(_))
                )
            })
            .or_else(|| options().next());
        V::String(selected.map_or_else(String::new, |option| {
            self.attr(option, "value")
                .and_then(|value| value.text().map(str::to_owned))
                .unwrap_or_else(|| self.element_text(option))
        }))
    }

    fn class_tokens(&self, index: usize) -> Option<Vec<String>> {
        match self.attr(index, "class") {
            Some(AttrRuntime::Present(text)) => {
                let mut out = Vec::new();
                for token in text.split_ascii_whitespace() {
                    if !out.iter().any(|existing| existing == token) {
                        out.push(token.to_owned());
                    }
                }
                Some(out)
            }
            Some(AttrRuntime::Absent) | None => Some(vec![]),
            Some(AttrRuntime::Unknown(_)) => None,
        }
    }

    fn write_class_tokens(&mut self, index: usize, tokens: Vec<String>) {
        self.set_attr(index, "class", AttrRuntime::Present(tokens.join(" ")));
    }

    pub(super) fn class_list_method(
        &mut self,
        index: usize,
        method: &str,
        args: &[V<'a>],
    ) -> V<'a> {
        let token = args.first().and_then(js_string_value);
        let Some(token) = token else {
            return V::unknown("unproven class token");
        };
        if token.is_empty() || token.chars().any(char::is_whitespace) {
            return V::unknown("invalid class token");
        }
        match method {
            "contains" => self
                .class_tokens(index)
                .map(|tokens| V::Bool(tokens.contains(&token)))
                .unwrap_or_else(|| V::unknown("element class list is unproven")),
            "add" | "remove" | "toggle" => {
                let Some(mut tokens) = self.class_tokens(index) else {
                    return V::unknown("element class list is unproven");
                };
                let present = tokens.iter().position(|existing| *existing == token);
                let result = match method {
                    "add" => {
                        if present.is_none() {
                            tokens.push(token);
                        }
                        V::Undefined
                    }
                    "remove" => {
                        if let Some(position) = present {
                            tokens.remove(position);
                        }
                        V::Undefined
                    }
                    _ => {
                        let force = args.get(1).and_then(truthiness);
                        let add = match force {
                            Some(force) => force,
                            None => present.is_none(),
                        };
                        if add && present.is_none() {
                            tokens.push(token);
                        } else if !add && let Some(position) = present {
                            tokens.remove(position);
                        }
                        V::Bool(add)
                    }
                };
                self.write_class_tokens(index, tokens);
                result
            }
            _ => V::unknown(format!("unsupported classList method {method}")),
        }
    }

    pub(super) fn assign_reflected_attr(&mut self, index: usize, name: &str, value: V<'a>) {
        let runtime = match js_string_value(&value) {
            Some(text) if !value.is_unknown() => AttrRuntime::Present(text),
            _ => AttrRuntime::Unknown(format!("unproven value assigned to `{name}`")),
        };
        self.set_attr(index, name, runtime);
    }

    pub(super) fn set_element_property(
        &mut self,
        index: usize,
        property: &str,
        value: V<'a>,
    ) -> bool {
        match property {
            "textContent" => {
                self.set_text(
                    index,
                    value,
                    "unproven value assigned to textContent".into(),
                );
                true
            }
            "className" => {
                self.assign_reflected_attr(index, "class", value);
                true
            }
            "tabIndex" => {
                self.assign_reflected_attr(index, "tabindex", value);
                true
            }
            "lang" | "href" | "alt" | "src" | "id" | "title" | "type" | "value" => {
                self.assign_reflected_attr(index, property, value);
                true
            }
            "innerHTML" | "outerHTML" => {
                self.text.insert(
                    index,
                    TextFact::Unknown(format!("unparsed HTML assigned to {property}")),
                );
                true
            }
            _ => false,
        }
    }
}

pub(super) fn dataset_name(property: &str) -> String {
    let mut out = String::from("data-");
    for c in property.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn static_attr_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => String::new(),
        Value::Bool(false) => "false".into(),
        Value::Number(number) => number.to_string(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

pub(super) fn initial_attrs(dom: &Dom, index: usize) -> BTreeMap<String, AttrRuntime> {
    dom.nodes[index]
        .attrs
        .iter()
        .map(|(name, value)| (name.clone(), AttrRuntime::Present(static_attr_text(value))))
        .collect()
}

fn initial_text(dom: &Dom, index: usize) -> String {
    fn visit(dom: &Dom, index: usize, out: &mut String) {
        let node = &dom.nodes[index];
        if let Some(text) = &node.text {
            out.push_str(text);
        }
        for child in &node.children {
            visit(dom, *child, out);
        }
    }
    let mut out = String::new();
    visit(dom, index, &mut out);
    out
}

fn push_descendants(dom: &Dom, index: usize, out: &mut Vec<usize>) {
    for child in &dom.nodes[index].children {
        if dom.nodes[*child].tag.is_some() {
            out.push(*child);
        }
        push_descendants(dom, *child, out);
    }
}
