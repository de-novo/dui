//! Which rules of the built CSS select a model element.

use super::style::Screen;
use crate::js::{self, SPACE, items, literal};
use regex::Regex;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

const HTML: &str = "http://www.w3.org/1999/xhtml";
const SVG: &str = "http://www.w3.org/2000/svg";

/// Compounds, and the combinator before each compound after the first.
#[derive(Clone, Copy)]
struct Complex<'a> {
    compounds: &'a [Value],
    combinators: &'a [Value],
}

pub struct Matcher<'a> {
    pub screen: &'a Screen<'a>,
    pub rules: &'a [Value],
}

fn normalized(property: &str) -> String {
    property.replace('-', "").to_lowercase()
}

fn supplies(rule: &Value, wanted: &str) -> bool {
    let named = |value: &Value| normalized(&js::text(&value["cssProperty"])) == wanted;
    items(&rule["declarations"]).iter().any(|declaration| {
        named(declaration)
            || ["longhands", "omittedLonghandResets"]
                .iter()
                .any(|name| items(&declaration[name]).iter().any(named))
    })
}

fn nth(argument: &Value, index: usize) -> bool {
    static STEP: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"^([+-]?[0-9]*)n([+-][0-9]+)?$").ok());
    let Some(argument) = argument.as_str() else {
        return false;
    };
    let text = js::without_spaces(argument).to_lowercase();
    let index = i64::try_from(index).unwrap_or(i64::MAX);
    match text.as_str() {
        "odd" => return index % 2 == 1,
        "even" => return index % 2 == 0,
        _ => {}
    }
    if let Ok(exact) = text.parse::<i64>() {
        return index == exact;
    }
    let Some(found) = STEP.as_ref().and_then(|step| step.captures(&text)) else {
        return false;
    };
    let step = match &found[1] {
        "" | "+" => 1,
        "-" => -1,
        digits => digits.parse().unwrap_or(0),
    };
    let start = found
        .get(2)
        .and_then(|digits| digits.as_str().parse::<i64>().ok())
        .unwrap_or(0);
    let distance = index - start;
    match step {
        0 => distance == 0,
        step => distance % step == 0 && distance / step >= 0,
    }
}

impl Matcher<'_> {
    /// The identifiers of the rules that select the element and set the property.
    pub fn rules_for(&self, node: usize, property: &str) -> Vec<Value> {
        let wanted = normalized(property);
        self.rules
            .iter()
            .filter(|rule| {
                supplies(rule, &wanted)
                    && self.screen.rule_holds(rule)
                    && self.selects(&rule["selectorAst"], node)
            })
            .map(|rule| rule["id"].clone())
            .collect()
    }

    fn value(&self, node: usize) -> &Value {
        self.screen.nodes[node].value
    }

    fn parent(&self, node: usize) -> Option<usize> {
        self.screen.nodes[node].parent
    }

    fn children(&self, node: usize) -> &[usize] {
        &self.screen.nodes[node].children
    }

    fn siblings(&self, node: usize) -> &[usize] {
        self.parent(node)
            .map_or(&[], |parent| self.children(parent))
    }

    fn position(&self, node: usize) -> Option<usize> {
        self.siblings(node).iter().position(|other| *other == node)
    }

    fn before(&self, node: usize) -> &[usize] {
        &self.siblings(node)[..self.position(node).unwrap_or(0)]
    }

    fn after(&self, node: usize) -> &[usize] {
        let next = self.position(node).map_or(0, |at| at + 1);
        &self.siblings(node)[next..]
    }

    fn descendants(&self, node: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut open: Vec<_> = self.children(node).to_vec();
        while let Some(next) = open.pop() {
            out.push(next);
            open.extend(self.children(next));
        }
        out
    }

    fn tag(&self, node: usize) -> String {
        js::lower(&self.value(node)["tag"])
    }

    /// HTML tree construction: `svg` opens the SVG namespace and `foreignObject` returns to
    /// HTML. dui does not model MathML, so an element inside `math` is never proven HTML.
    fn namespace(&self, node: usize) -> Option<&'static str> {
        for current in self.screen.chain(node) {
            match self.tag(current).as_str() {
                "foreignobject" if current != node => return Some(HTML),
                "svg" => return Some(SVG),
                "math" => return None,
                _ => {}
            }
        }
        Some(HTML)
    }

    fn classes(&self, node: usize) -> BTreeSet<&str> {
        let element = self.value(node);
        let evidence = &element["classEvidence"];
        if js::truthy(evidence) {
            return items(&evidence["classes"])
                .iter()
                .filter(|fact| fact["presence"] == "present")
                .filter_map(|fact| fact["name"].as_str())
                .collect();
        }
        let props = &element["props"];
        ["className", "class"]
            .into_iter()
            .map(|name| &props[name])
            .find(|value| !value.is_null())
            .and_then(literal)
            .and_then(Value::as_str)
            .map(|classes| js::words(classes).collect())
            .unwrap_or_default()
    }

    fn attributes(&self, node: usize) -> BTreeMap<String, String> {
        let props = self.value(node)["props"].as_object();
        props
            .into_iter()
            .flatten()
            .filter(|(name, _)| {
                !matches!(name.as_str(), "children" | "key" | "ref" | "style")
                    && !name.starts_with("on")
                    && !name.starts_with("...")
            })
            .filter_map(|(name, value)| {
                let value = literal(value)?;
                let name = match name.as_str() {
                    "className" => "class".to_owned(),
                    "htmlFor" => "for".to_owned(),
                    name => name.to_lowercase(),
                };
                (value.is_string() || value.is_number() || value.is_boolean())
                    .then(|| (name, js::text(value)))
            })
            .collect()
    }

    fn compound(&self, compound: &Value, node: usize) -> bool {
        let pseudo = items(&compound["pseudoClasses"]);
        if pseudo.iter().any(|pseudo| pseudo["element"] == true) {
            return false;
        }
        if let Some(namespace) = compound["namespace"].as_str()
            && self.namespace(node) != Some(namespace)
        {
            return false;
        }
        if js::truthy(&compound["tag"]) && self.tag(node) != js::lower(&compound["tag"]) {
            return false;
        }
        let classes = self.classes(node);
        let named = |name: &Value| name.as_str().is_some_and(|name| classes.contains(name));
        if !items(&compound["classes"]).iter().all(named) {
            return false;
        }
        let attributes = self.attributes(node);
        let identified = |id: &Value| attributes.get("id").map(String::as_str) == id.as_str();
        items(&compound["ids"]).iter().all(identified)
            && items(&compound["attributes"])
                .iter()
                .all(|selector| attribute(selector, &attributes))
            && pseudo.iter().all(|pseudo| self.pseudo(pseudo, node))
    }

    /// Whether the element ends the complex selector.
    fn complex(&self, selector: Complex<'_>, node: usize) -> bool {
        let Some((last, compounds)) = selector.compounds.split_last() else {
            return false;
        };
        if !self.compound(last, node) {
            return false;
        }
        if compounds.is_empty() {
            return true;
        }
        let rest = Complex {
            compounds,
            ..selector
        };
        let combinator = selector.combinators.get(compounds.len() - 1);
        let combinator = combinator.and_then(Value::as_str).unwrap_or("descendant");
        let ends = |node: usize| self.complex(rest, node);
        match combinator {
            "child" => self.parent(node).is_some_and(ends),
            "descendant" => self.screen.chain(node).skip(1).any(ends),
            "adjacent-sibling" => self.before(node).last().copied().is_some_and(ends),
            "general-sibling" => self.before(node).iter().copied().any(ends),
            _ => false,
        }
    }

    fn selects(&self, selector: &Value, node: usize) -> bool {
        selector["parseError"] != true
            && self.complex(
                Complex {
                    compounds: items(&selector["compounds"]),
                    combinators: items(&selector["combinators"]),
                },
                node,
            )
    }

    /// Whether an element that `:has()` looks at from here ends the relative selector.
    fn relative(&self, selector: &Value, node: usize) -> bool {
        let compounds = items(&selector["compounds"]);
        let combinators = items(&selector["combinators"]);
        let (Some((leading, combinators)), true) = (
            combinators.split_first(),
            combinators.len() == compounds.len(),
        ) else {
            return self
                .descendants(node)
                .into_iter()
                .any(|node| self.selects(selector, node));
        };
        let candidates = match leading.as_str() {
            Some("child") => self.children(node).to_vec(),
            Some("adjacent-sibling") => self.after(node).iter().take(1).copied().collect(),
            Some("general-sibling") => self.after(node).to_vec(),
            Some(_) | None => self.descendants(node),
        };
        let selector = Complex {
            compounds,
            combinators,
        };
        candidates
            .into_iter()
            .any(|node| self.complex(selector, node))
    }

    fn pseudo(&self, pseudo: &Value, node: usize) -> bool {
        let selectors = items(&pseudo["selectors"]);
        let argument = &pseudo["argument"];
        let any = || {
            selectors
                .iter()
                .any(|selector| self.selects(selector, node))
        };
        let siblings = self.siblings(node);
        // One-based from the start and from the end, among all siblings or those of its type.
        let place = |among: &[usize]| {
            let index = among.iter().position(|other| *other == node);
            let index = index.map_or(0, |at| at + 1);
            (index, among.len() - index + 1)
        };
        let same_type = || -> Vec<usize> {
            let tag = self.tag(node);
            let same = |other: &usize| self.tag(*other) == tag;
            siblings.iter().copied().filter(same).collect()
        };
        match pseudo["name"].as_str().unwrap_or_default() {
            "is" | "where" => any(),
            "not" => !any(),
            "has" => selectors
                .iter()
                .any(|selector| self.relative(selector, node)),
            "root" => self.parent(node).is_none(),
            "first-child" => place(siblings).0 == 1,
            "last-child" => place(siblings).1 == 1,
            "only-child" => siblings.len() == 1,
            "nth-child" => nth(argument, place(siblings).0),
            "nth-last-child" => nth(argument, place(siblings).1),
            "first-of-type" => place(&same_type()).0 == 1,
            "last-of-type" => place(&same_type()).1 == 1,
            "only-of-type" => same_type().len() == 1,
            "nth-of-type" => nth(argument, place(&same_type()).0),
            "nth-last-of-type" => nth(argument, place(&same_type()).1),
            "empty" => items(&self.value(node)["children"])
                .iter()
                .all(|child| child["kind"] != "element"),
            // Interaction and control states are not evidence of the settled screen.
            _ => false,
        }
    }
}

fn attribute(selector: &Value, attributes: &BTreeMap<String, String>) -> bool {
    static SPACES: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(&format!("{SPACE}+")).ok());
    let Some(actual) = attributes.get(&js::lower(&selector["name"])) else {
        return false;
    };
    let Some(operator) = selector["operator"].as_str() else {
        return true;
    };
    let fold = |text: String| {
        if js::truthy(&selector["caseInsensitive"]) {
            text.to_lowercase()
        } else {
            text
        }
    };
    let actual = fold(actual.clone());
    let expected = fold(js::text(&selector["value"]));
    let part = !expected.is_empty();
    match operator {
        "equals" => actual == expected,
        "includes" => SPACES
            .as_ref()
            .is_some_and(|spaces| spaces.split(&actual).any(|word| word == expected)),
        "dash-match" => actual
            .strip_prefix(&expected)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('-')),
        "prefix" => part && actual.starts_with(&expected),
        "suffix" => part && actual.ends_with(&expected),
        "substring" => part && actual.contains(&expected),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
