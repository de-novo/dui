//! Pairs model elements with Chrome elements by identity.
//!
//! The aligner uses ordered tree traversals and element identity evidence (tag, id,
//! classes, attributes, text, depth, and static-document xpath) instead of assuming
//! that the model and Chrome enumerations start at the same element.

use crate::js::{self, items, literal};
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// One element of the model tree, in document order.
pub struct Node<'a> {
    pub value: &'a Value,
    pub parent: Option<usize>,
    /// Elements that are direct children, without those below a text or fragment.
    pub children: Vec<usize>,
    depth: usize,
    xpath: Option<String>,
}

fn is_element(node: &Value) -> bool {
    node["kind"] == "element" || (node["tag"].is_string() && node["style"].is_array())
}

pub fn collect_model(root: &Value) -> Vec<Node<'_>> {
    fn visit<'a>(
        nodes: &mut Vec<Node<'a>>,
        value: &'a Value,
        parent: Option<usize>,
        depth: usize,
        path: Option<String>,
    ) -> Option<usize> {
        let own = is_element(value).then(|| {
            nodes.push(Node {
                value,
                parent,
                children: Vec::new(),
                depth,
                xpath: path.clone(),
            });
            nodes.len() - 1
        });
        let mut seen = HashMap::<String, usize>::new();
        for child in items(&value["children"]) {
            let child_path = (child["kind"] == "element")
                .then_some(path.as_ref())
                .flatten()
                .map(|path| {
                    let tag = js::lower(&child["tag"]);
                    let ordinal = seen.entry(tag.clone()).or_default();
                    *ordinal += 1;
                    format!("{path}/{tag}[{ordinal}]")
                });
            let index = visit(
                nodes,
                child,
                own.or(parent),
                depth + usize::from(own.is_some()),
                child_path,
            );
            if let (Some(own), Some(index)) = (own, index) {
                nodes[own].children.push(index);
            }
        }
        own
    }
    let path = match js::lower(&root["tag"]).as_str() {
        "body" => Some("/html[1]/body[1]"),
        "html" => Some("/html[1]"),
        _ => None,
    };
    let mut nodes = Vec::new();
    visit(&mut nodes, root, None, 0, path.map(str::to_owned));
    nodes
}

#[derive(Clone, Default)]
pub struct Element {
    pub tag: String,
    pub depth: f64,
    pub id: Option<String>,
    pub test_id: Option<String>,
    pub classes: Vec<String>,
    pub attributes: BTreeMap<String, String>,
    pub own_text: String,
    pub inner_text: String,
    pub xpath: Option<String>,
}

fn unique_words(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    js::words(text)
        .filter(|word| seen.insert(*word))
        .map(str::to_owned)
        .collect()
}

fn part_text(part: &Value) -> String {
    match part["kind"].as_str() {
        Some("literal" | "text") => js::text(&part["value"]),
        Some(_) | None => String::new(),
    }
}

fn node_text(node: &Value) -> String {
    items(&node["parts"]).iter().map(part_text).collect()
}

fn own_text(node: &Value) -> String {
    let texts: Vec<_> = items(&node["children"])
        .iter()
        .filter(|child| child["kind"] == "text")
        .map(node_text)
        .collect();
    js::collapse(&texts.join(" "))
}

fn all_text(node: &Value) -> String {
    fn visit(node: &Value, texts: &mut Vec<String>) {
        if node["kind"] == "text" {
            texts.push(node_text(node));
        }
        for child in items(&node["children"]) {
            visit(child, texts);
        }
    }
    let mut texts = Vec::new();
    visit(node, &mut texts);
    js::collapse(&texts.join(" "))
}

pub fn model_elements(nodes: &[&Node<'_>]) -> Vec<Element> {
    nodes
        .iter()
        .map(|node| {
            let props = &node.value["props"];
            let text = |name: &str| {
                literal(&props[name])
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
            };
            let attributes = props
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(name, value)| {
                    let value = literal(value)?;
                    (value.is_string() || value.is_number() || value.is_boolean())
                        .then(|| (name.clone(), js::text(value)))
                });
            Element {
                tag: js::lower(&node.value["tag"]),
                depth: node.depth as f64,
                id: text("id"),
                test_id: text("data-testid"),
                classes: text("className")
                    .or_else(|| text("class"))
                    .map(|classes| unique_words(&classes))
                    .unwrap_or_default(),
                attributes: attributes.collect(),
                own_text: own_text(node.value),
                inner_text: all_text(node.value),
                xpath: node.xpath.clone(),
            }
        })
        .collect()
}

/// How many steps an xpath has below the document element.
fn xpath_depth(element: &Value) -> i64 {
    let xpath = js::text(&element["xpath"]);
    xpath.split('/').filter(|part| !part.is_empty()).count() as i64 - 1
}

pub fn chrome_elements(elements: &[&Value]) -> Vec<Element> {
    let present = |value: &Value| (!value.is_null()).then(|| js::text(value));
    elements
        .iter()
        .map(|element| {
            let attributes = &element["attributes"];
            let text = &element["text"];
            Element {
                tag: js::lower(&element["tag"]),
                depth: xpath_depth(element).max(0) as f64,
                id: present(&element["id"]).or_else(|| present(&attributes["id"])),
                test_id: present(&attributes["data-testid"]),
                classes: match element["classes"].as_array() {
                    Some(classes) => classes.iter().map(js::text).collect(),
                    None => attributes["class"]
                        .as_str()
                        .map(unique_words)
                        .unwrap_or_default(),
                },
                attributes: attributes
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(name, value)| (name.clone(), js::text(value)))
                    .collect(),
                own_text: js::collapse(&js::text(&text["own"])),
                inner_text: present(&text["inner"])
                    .or_else(|| present(&text["textContent"]))
                    .map(|text| js::collapse(&text))
                    .unwrap_or_default(),
                xpath: present(&element["xpath"]),
            }
        })
        .collect()
}

/// The elements in `<body>`, all when the dump has none.
pub fn body_elements(chrome: &Value, include_body: bool) -> Vec<&Value> {
    let elements = items(&chrome["elements"]);
    let Some(body) = elements.iter().find(|element| element["tag"] == "body") else {
        return elements.iter().collect();
    };
    let prefix = format!("{}/", js::text(&body["xpath"]));
    elements
        .iter()
        .filter(|element| {
            (include_body && element["xpath"] == body["xpath"])
                || js::text(&element["xpath"]).starts_with(&prefix)
        })
        .collect()
}

/// Tells the elements of one dump apart by their place in it. Their recorded `index` can be absent
/// or repeated in a damaged dump, which would make an element its own ancestor.
pub fn chrome_identity(element: &Value) -> usize {
    std::ptr::from_ref(element).addr()
}

pub fn chrome_parents(chrome: &Value) -> HashMap<usize, &Value> {
    let mut parents = HashMap::new();
    let mut open: Vec<(&Value, i64)> = Vec::new();
    for element in items(&chrome["elements"]) {
        let depth = xpath_depth(element);
        while open.last().is_some_and(|(_, parent)| *parent >= depth) {
            open.pop();
        }
        if let Some((parent, _)) = open.last() {
            parents.insert(chrome_identity(element), *parent);
        }
        open.push((element, depth));
    }
    parents
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Identity,
    /// The historical document-order pairing, kept for comparison.
    Order,
}

fn plain<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    js::number(*value).serialize(serializer)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub model_index: usize,
    pub chrome_index: usize,
    #[serde(serialize_with = "plain")]
    pub score: f64,
    #[serde(serialize_with = "plain")]
    pub confidence: f64,
    pub tag_match: bool,
    pub reasons: Vec<String>,
}

pub struct Alignment {
    pub mode: Mode,
    pub model: usize,
    pub chrome: usize,
    pub pairs: Vec<Pair>,
}

impl Alignment {
    pub fn tag_mismatches(&self) -> impl Iterator<Item = &Pair> {
        self.pairs.iter().filter(|pair| !pair.tag_match)
    }

    pub fn low_confidence(&self) -> impl Iterator<Item = &Pair> {
        self.pairs.iter().filter(|pair| pair.confidence < 0.28)
    }

    pub fn mean_confidence(&self) -> f64 {
        if self.pairs.is_empty() {
            return 0.;
        }
        let sum: f64 = self
            .pairs
            .iter()
            .fold(0., |sum, pair| sum + pair.confidence);
        sum / self.pairs.len() as f64
    }
}

fn text_score(a: &Element, b: &Element) -> Option<(f64, String)> {
    let mut best: Option<(f64, String)> = None;
    for (left, right, label) in [
        (&a.own_text, &b.own_text, "own text"),
        (&a.inner_text, &b.inner_text, "text"),
    ] {
        if left.is_empty() || right.is_empty() {
            continue;
        }
        let (score, how) = if left == right {
            (if js::length(left) >= 3 { 6. } else { 2. }, "matches")
        } else if js::length(left) >= 4 && right.contains(left.as_str()) {
            (3., "is contained")
        } else if js::length(right) >= 4 && left.contains(right.as_str()) {
            (3., "contains")
        } else {
            continue;
        };
        if best.as_ref().is_none_or(|(best, _)| score > *best) {
            best = Some((score, format!("{label} {how}")));
        }
    }
    best
}

/// Utility classes that say nothing about which element carries them.
const COMMON_CLASSES: [&str; 12] = [
    "flex",
    "grid",
    "block",
    "inline",
    "hidden",
    "relative",
    "absolute",
    "fixed",
    "w-full",
    "h-full",
    "text-sm",
    "text-center",
];

fn class_score(a: &Element, b: &Element) -> Option<(f64, String)> {
    let shared: Vec<_> = a
        .classes
        .iter()
        .filter(|name| b.classes.contains(name))
        .map(String::as_str)
        .collect();
    if shared.is_empty() {
        return None;
    }
    let rare = shared
        .iter()
        .filter(|name| !COMMON_CLASSES.contains(name))
        .count();
    let score = (shared.len() as f64 * 0.8 + rare as f64 * 1.5).min(6.);
    let named = &shared[..shared.len().min(4)];
    Some((score, format!("classes {}", named.join(" "))))
}

const IDENTITY_ATTRIBUTES: [&str; 9] = [
    "role",
    "type",
    "href",
    "src",
    "alt",
    "placeholder",
    "aria-label",
    "for",
    "value",
];

fn same(a: Option<&String>, b: Option<&String>) -> bool {
    a.is_some_and(|value| !value.is_empty()) && a == b
}

fn shared_attributes(a: &Element, b: &Element) -> Vec<&'static str> {
    IDENTITY_ATTRIBUTES
        .into_iter()
        .filter(|name| same(a.attributes.get(*name), b.attributes.get(*name)))
        .collect()
}

fn evidence(a: &Element, b: &Element) -> (f64, Vec<String>) {
    let (mut score, tag) = if a.tag == b.tag {
        (2.5, "tag")
    } else {
        (-9., "tag mismatch")
    };
    let mut reasons = vec![tag.to_owned()];
    for (a, b, points, reason) in [
        (&a.xpath, &b.xpath, 8., "xpath"),
        (&a.id, &b.id, 9., "id"),
        (&a.test_id, &b.test_id, 9., "data-testid"),
    ] {
        if same(a.as_ref(), b.as_ref()) {
            score += points;
            reasons.push(reason.to_owned());
        }
    }
    for (points, reason) in [class_score(a, b), text_score(a, b)].into_iter().flatten() {
        score += points;
        reasons.push(reason);
    }
    let attributes = shared_attributes(a, b);
    if !attributes.is_empty() {
        let points = attributes.iter().fold(0., |sum, name| {
            sum + if matches!(*name, "href" | "src") {
                2.5
            } else {
                1.5
            }
        });
        score += f64::min(5., points);
        let named = &attributes[..attributes.len().min(3)];
        reasons.push(format!("attributes {}", named.join(" ")));
    }
    let depth = (a.depth - b.depth).abs();
    if depth != 0. {
        score -= depth.min(3.) * 0.15;
    }
    (score, reasons)
}

fn pair(model_index: usize, chrome_index: usize, a: &Element, b: &Element) -> Pair {
    let (score, reasons) = evidence(a, b);
    let tag_match = a.tag == b.tag;
    Pair {
        model_index,
        chrome_index,
        score,
        confidence: (score / if tag_match { 14. } else { 24. }).clamp(0., 1.),
        tag_match,
        reasons,
    }
}

fn class_frequency(elements: &[Element]) -> HashMap<&str, usize> {
    let mut counts = HashMap::new();
    for element in elements {
        for name in element.classes.iter().collect::<BTreeSet<_>>() {
            *counts.entry(name.as_str()).or_default() += 1;
        }
    }
    counts
}

/// The nearest preceding element with a smaller depth, per element, in document order.
fn parents(elements: &[Element]) -> Vec<Option<usize>> {
    let mut open: Vec<usize> = Vec::new();
    elements
        .iter()
        .enumerate()
        .map(|(index, element)| {
            while open
                .last()
                .is_some_and(|last| elements[*last].depth >= element.depth)
            {
                open.pop();
            }
            let parent = open.last().copied();
            open.push(index);
            parent
        })
        .collect()
}

fn depth_offset(model: &[Element], chrome: &[Element]) -> f64 {
    let Some(first) = model.first() else {
        return 0.;
    };
    let root = Element {
        depth: 0.,
        ..first.clone()
    };
    let mut best: Option<(f64, f64)> = None;
    for candidate in chrome.iter().take(50) {
        let level = Element {
            depth: 0.,
            ..candidate.clone()
        };
        let (score, _) = evidence(&root, &level);
        if candidate.tag != first.tag || score <= 2.5 {
            continue;
        }
        if best.is_none_or(|(best, _)| score > best) {
            best = Some((score, candidate.depth - first.depth));
        }
    }
    best.map_or(0., |(_, offset)| offset)
}

fn align_order(model: &[Element], chrome: &[Element]) -> Vec<Pair> {
    model
        .iter()
        .zip(chrome)
        .enumerate()
        .map(|(index, (a, b))| pair(index, index, a, b))
        .collect()
}

#[derive(Clone, Copy)]
enum Step {
    Pair,
    SkipModel,
    SkipChrome,
}

/// The best sequence of pairs, in document order, that the evidence supports.
fn sequence(model: &[Element], chrome: &[Element]) -> Vec<(usize, usize)> {
    const GAP: f64 = -2.2;
    let width = chrome.len() + 1;
    let mut trace = vec![Step::SkipChrome; (model.len() + 1) * width];
    let mut previous = vec![0.; width];
    for column in 1..width {
        previous[column] = previous[column - 1] + GAP;
    }
    for (row, a) in model.iter().enumerate() {
        let start = (row + 1) * width;
        let mut current = vec![0.; width];
        current[0] = previous[0] + GAP;
        trace[start] = Step::SkipModel;
        for (column, b) in chrome.iter().enumerate() {
            let mut best = (previous[column] + evidence(a, b).0, Step::Pair);
            for other in [
                (previous[column + 1] + GAP, Step::SkipModel),
                (current[column] + GAP, Step::SkipChrome),
            ] {
                if other.0 > best.0 {
                    best = other;
                }
            }
            (current[column + 1], trace[start + column + 1]) = best;
        }
        previous = current;
    }
    let (mut row, mut column) = (model.len(), chrome.len());
    let mut pairs = Vec::new();
    while row > 0 || column > 0 {
        match trace[row * width + column] {
            Step::Pair => {
                row -= 1;
                column -= 1;
                pairs.push((row, column));
            }
            Step::SkipModel => row -= 1,
            Step::SkipChrome => column -= 1,
        }
    }
    pairs.reverse();
    pairs
}

fn align_identity(model: &[Element], chrome: &[Element]) -> Vec<Pair> {
    if model.is_empty() || chrome.is_empty() {
        return Vec::new();
    }
    let offset = depth_offset(model, chrome);
    let shift = |elements: &[Element], by: f64| -> Vec<_> {
        elements
            .iter()
            .map(|element| Element {
                depth: element.depth + by,
                ..element.clone()
            })
            .collect()
    };
    let steps = sequence(model, &shift(chrome, -offset));
    let shifted = shift(model, offset);
    let frequency = [class_frequency(model), class_frequency(chrome)];
    let rare = |name: &str| {
        frequency
            .iter()
            .all(|counts| counts.get(name).is_none_or(|count| *count <= 3))
    };
    // Sequence alignment may propose same-tag pairs joined only by ubiquitous utility
    // classes. Those pairs are sequence hypotheses, not oracle identities; without an
    // independent anchor they must stay unpaired instead of producing false style verdicts.
    let independent = |a: &Element, b: &Element| {
        same(a.xpath.as_ref(), b.xpath.as_ref())
            || same(a.id.as_ref(), b.id.as_ref())
            || same(a.test_id.as_ref(), b.test_id.as_ref())
            || text_score(a, b).is_some()
            || !shared_attributes(a, b).is_empty()
            || a.classes
                .iter()
                .any(|name| b.classes.contains(name) && rare(name))
    };
    // A candidate without independent identity evidence is still a valid oracle pair when it is
    // structurally consistent: same tag, and its parent in each document is itself an accepted
    // pair. That keeps anchorless children of anchored containers comparable while rejecting
    // sequence-alignment pairs that cross unrelated subtrees (their parents are not paired).
    let [model_parents, chrome_parents] = [parents(model), parents(chrome)];
    let mut accepted = HashMap::new();
    let mut pairs = Vec::new();
    for (row, column) in steps {
        let (a, b) = (&shifted[row], &chrome[column]);
        let mut pair = pair(row, column, a, b);
        if pair.score <= if pair.tag_match { 1.2 } else { 4. } {
            continue;
        }
        if !independent(a, b) {
            let anchored = pair.tag_match
                && model_parents[row]
                    .zip(chrome_parents[column])
                    .is_some_and(|(model, chrome)| accepted.get(&model) == Some(&chrome));
            if !anchored {
                continue;
            }
            pair.reasons.push("structural parent pair".to_owned());
        }
        accepted.insert(row, column);
        pairs.push(pair);
    }
    pairs
}

pub fn align(model: &[Element], chrome: &[Element], mode: Mode) -> Alignment {
    Alignment {
        mode,
        model: model.len(),
        chrome: chrome.len(),
        pairs: match mode {
            Mode::Identity => align_identity(model, chrome),
            Mode::Order => align_order(model, chrome),
        },
    }
}

#[cfg(test)]
mod tests;
