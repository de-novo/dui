//! The compared facts of one component and one reference.

use super::{
    compare,
    selector::Matcher,
    style::{Declarations, Screen},
    unverified::{self, Unverified},
    value::{self, Expected},
    visibility::{self, Visibility},
};
use crate::{
    alignment::{
        self, Alignment, Mode, Node, Pair, align, body_elements, chrome_elements, chrome_identity,
        chrome_parents,
    },
    determinism::{self, Reference},
    js::{self, items, literal},
    missing::PROPERTIES,
};
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};

pub type Row = Map<String, Value>;

const EVIDENCE_MISSING: &str = "style evidence missing";
const PRE_SCRIPT: &str = "pre-script document: unexecuted script effects are unproven";

/// Observed form-control IDL state fields and the executed-model props that carry them.
const CONTROL_STATE: [(&str, &str); 5] = [
    ("value", "data-dui-control-value"),
    ("checked", "data-dui-control-checked"),
    ("indeterminate", "data-dui-control-indeterminate"),
    ("selected", "data-dui-control-selected"),
    ("selectedIndex", "data-dui-control-selected-index"),
];

/// How a compared fact ended.
enum Outcome<'a> {
    Match(&'a str),
    Wrong(&'a str, Option<&'a str>),
    Unresolved(Option<&'a str>),
    NotComparable(&'a str),
}

fn set(row: &mut Row, name: &str, value: impl Into<Value>) {
    let value = value.into();
    if !value.is_null() {
        row.insert(name.to_owned(), value);
    }
}

fn finish(mut row: Row, outcome: Outcome<'_>) -> Row {
    let (name, compared, reason) = match outcome {
        Outcome::Match(value) => ("match", Some(value), None),
        Outcome::Wrong(value, reason) => ("wrong", Some(value), reason),
        Outcome::Unresolved(reason) => ("unresolved", None, reason),
        Outcome::NotComparable(reason) => ("not-comparable", None, Some(reason)),
    };
    set(&mut row, "outcome", name);
    set(&mut row, "comparedValue", compared);
    set(&mut row, "reason", reason);
    row
}

pub struct Audit<'a> {
    model: &'a Value,
    screen: &'a Screen<'a>,
    rules: Matcher<'a>,
    parents: HashMap<usize, &'a Value>,
    /// The Chrome elements that were drawn.
    pub drawn: Vec<&'a Value>,
    hidden: Vec<&'a Value>,
    /// The nodes of the audited elements. Those in an opaque package are left out.
    pub audited: Vec<usize>,
    pub alignment: Alignment,
    /// The Chrome element of each paired node.
    paired: HashMap<usize, usize>,
    pre_script: bool,
    unproven_families: BTreeSet<String>,
    pub rows: Vec<Row>,
}

fn elements(nodes: &[Node<'_>], audited: &[usize]) -> Vec<alignment::Element> {
    let nodes: Vec<_> = audited.iter().map(|node| &nodes[*node]).collect();
    alignment::model_elements(&nodes)
}

/// Families with a face that may or may not apply to the screen.
fn unproven_families(model: &Value) -> BTreeSet<String> {
    items(&model["documentStyle"]["fontFaces"])
        .iter()
        .filter(|face| {
            let status = &face["screenEvidence"]["status"];
            status != "applies" && status != "does-not-apply"
        })
        .filter_map(|face| face["family"].as_str())
        .map(|family| js::collapse(family).to_lowercase())
        .collect()
}

/// The style evidence of the screens that show the component.
pub fn evidence<'a>(model: &'a Value, component: &str) -> impl Iterator<Item = &'a Value> {
    let screens: BTreeSet<_> = items(&model["screens"])
        .iter()
        .filter(|screen| screen["component"] == component)
        .filter_map(|screen| screen["id"].as_str())
        .collect();
    items(&model["documentStyle"]["styleEvidence"])
        .iter()
        .filter(move |entry| {
            entry["screen"]
                .as_str()
                .is_some_and(|screen| screens.contains(screen))
        })
}

/// A model without browserless execution whose target screen records `unproven-script`
/// describes the document before its scripts ran, while the Chrome reference is captured after
/// them. Visibility there can be changed by those scripts (for example a removed `hidden`
/// attribute), so a disagreement is unresolved rather than a proven wrong value.
fn is_pre_script(model: &Value, component: &str) -> bool {
    let executed = items(&model["diagnostics"])
        .iter()
        .any(|diagnostic| diagnostic["code"] == "browserless-execution");
    !executed
        && evidence(model, component)
            .any(|entry| items(&entry["observed"]).contains(&json!("unproven-script")))
}

impl<'a> Audit<'a> {
    pub fn new(
        model: &'a Value,
        component: &str,
        chrome: &'a Value,
        screen: &'a Screen<'a>,
        mode: Mode,
    ) -> Self {
        let nodes = screen.nodes;
        let opaque = |node: usize| {
            screen
                .chain(node)
                .any(|node| js::truthy(&nodes[node].value["module"]))
        };
        let audited: Vec<_> = (0..nodes.len()).filter(|node| !opaque(*node)).collect();
        let parents = chrome_parents(chrome);
        // The compatibility mode intentionally reproduces the historical audit input:
        // body itself was excluded and pairing started at its first rendered descendant.
        let body = body_elements(chrome, mode == Mode::Identity);
        let drawn: Vec<_> = body
            .iter()
            .copied()
            .filter(|element| element["rendered"] == true)
            .collect();
        let hidden = body
            .into_iter()
            .filter(|element| {
                element["rendered"] == false
                    && visibility::chrome_hidden(element, &parents).is_some()
            })
            .collect();
        let alignment = align(&elements(nodes, &audited), &chrome_elements(&drawn), mode);
        let paired = alignment
            .pairs
            .iter()
            .filter(|pair| pair.tag_match)
            .map(|pair| {
                (
                    audited[pair.model_index],
                    chrome_identity(drawn[pair.chrome_index]),
                )
            })
            .collect();
        Self {
            model,
            screen,
            rules: Matcher {
                screen,
                rules: items(&model["builtCssCascade"]["rules"]),
            },
            parents,
            drawn,
            hidden,
            audited,
            alignment,
            paired,
            pre_script: is_pre_script(model, component),
            unproven_families: unproven_families(model),
            rows: Vec::new(),
        }
    }

    pub fn nodes(&self) -> &[Node<'a>] {
        self.screen.nodes
    }

    /// Fill the rows in the order of the report.
    pub fn compare(&mut self) {
        let pairs: Vec<_> = self
            .alignment
            .pairs
            .iter()
            .filter(|pair| pair.tag_match)
            .cloned()
            .collect();
        for pair in &pairs {
            let (index, dom) = (pair.model_index, self.drawn[pair.chrome_index]);
            let node = self.audited[index];
            let active = self.screen.styles(node);
            self.visibility(index, dom, pair.confidence);
            self.missing(index, dom, pair.confidence, &active);
            self.declarations(index, dom, pair.confidence, &active);
        }
        self.hidden_leftovers();
        for pair in &pairs {
            self.control(pair);
        }
    }

    fn row(&self, index: usize, property: &str, confidence: f64) -> Row {
        let element = self.screen.nodes[self.audited[index]].value;
        let mut row = Row::new();
        set(&mut row, "elementIndex", index);
        set(&mut row, "nodeId", element["id"].clone());
        set(&mut row, "tag", element["tag"].clone());
        set(&mut row, "property", property);
        set(&mut row, "alignmentConfidence", js::number(confidence));
        row
    }

    fn visibility(&mut self, index: usize, dom: &Value, confidence: f64) {
        let shown = visibility::of_model(self.screen, self.audited[index]);
        let mut row = self.row(index, "visibility", confidence);
        if let Some(hidden) = visibility::chrome_hidden(dom, &self.parents) {
            set(&mut row, "cssProperty", "visibility");
            set(&mut row, "chrome", hidden);
            let (dui, outcome) = match &shown {
                Visibility::Hidden(reason) => (reason.as_str(), Outcome::Match(reason)),
                Visibility::Unresolved(reason) => ("unresolved", Outcome::Unresolved(Some(reason))),
                Visibility::Visible if self.pre_script => {
                    ("visible", Outcome::Unresolved(Some(PRE_SCRIPT)))
                }
                Visibility::Visible => (
                    "visible",
                    Outcome::Wrong(
                        "visible",
                        Some(
                            "visibility mismatch: Chrome hides element while dui paints it visible",
                        ),
                    ),
                ),
            };
            set(&mut row, "dui", dui);
            self.rows.push(finish(row, outcome));
            return;
        }
        let Visibility::Hidden(reason) = shown else {
            return;
        };
        if !reason.contains("display: none") {
            return;
        }
        set(&mut row, "cssProperty", "display");
        set(&mut row, "dui", reason.as_str());
        let display = dom["computed"]["display"].as_str().unwrap_or("rendered");
        set(&mut row, "chrome", display);
        // A computed display other than none does not prove a box: a never-rendered element
        // (for example SVG descriptive content) keeps `display: inline` without a layout box.
        // Only a non-empty border box from getBoundingClientRect proves Chrome paints it.
        let outcome = if visibility::box_area(dom) <= 0. {
            Outcome::NotComparable("Chrome element has no box; rendering is not proven")
        } else if self.pre_script {
            Outcome::Unresolved(Some(PRE_SCRIPT))
        } else {
            Outcome::Wrong(
                &reason,
                Some(
                    "visibility mismatch: dui hides element with display: none while Chrome renders it",
                ),
            )
        };
        self.rows.push(finish(row, outcome));
    }

    /// Values Chrome computes and no declaration of the model can produce. A rule of the built
    /// CSS that sets the property means extraction lost it, which is reported as `dropped`.
    fn missing(&mut self, index: usize, dom: &Value, confidence: f64, active: &Declarations<'_>) {
        let node = self.audited[index];
        let computed = &dom["computed"];
        let finish = |mut row: Row, css: &str, chrome: String, rules: Vec<Value>| {
            set(&mut row, "cssProperty", css);
            set(&mut row, "chrome", chrome);
            let outcome = if rules.is_empty() {
                "missing"
            } else {
                "dropped"
            };
            set(&mut row, "outcome", outcome);
            set(&mut row, "droppedRuleIds", rules);
            row
        };
        let known = |name: &str| computed[name].as_str().filter(|value| !value.is_empty());
        let dots = active.contains_key("dotColor") && active.contains_key("dotRadius");
        if let Some(image) = known("backgroundImage").filter(|image| *image != "none")
            && !active.contains_key("fillLayers")
            && !dots
        {
            let mut rules = self.rules.rules_for(node, "background-image");
            rules.extend(self.rules.rules_for(node, "background-size"));
            let size = computed["backgroundSize"].as_str().unwrap_or("auto");
            let mut row = finish(
                self.row(index, "fillLayers", confidence),
                "backgroundImage+backgroundSize",
                format!("{image}\n{size}"),
                rules,
            );
            set(&mut row, "initial", "none");
            self.rows.push(row);
        }
        let parent = self
            .parents
            .get(&chrome_identity(dom))
            .map_or(&Value::Null, |parent| &parent["computed"]);
        let active: BTreeSet<_> = active.keys().copied().collect();
        for property in PROPERTIES {
            if property.declared_by(&active) {
                continue;
            }
            let Some(value) = known(property.css) else {
                continue;
            };
            let inherited = parent[property.css].as_str();
            if property.is_default(value, inherited, computed["color"].as_str()) {
                continue;
            }
            let mut row = finish(
                self.row(index, property.model, confidence),
                property.css,
                value.to_owned(),
                self.rules.rules_for(node, property.css),
            );
            set(&mut row, "inheritedParentValue", inherited);
            set(&mut row, "initial", property.initial());
            self.rows.push(row);
        }
    }

    fn declarations(
        &mut self,
        index: usize,
        dom: &Value,
        confidence: f64,
        active: &Declarations<'_>,
    ) {
        let node = self.audited[index];
        let computed = &dom["computed"];
        for declaration in items(&self.screen.nodes[node].value["style"]) {
            let property = declaration["property"].as_str().unwrap_or_default();
            let applies = active
                .get(property)
                .is_some_and(|last| std::ptr::eq(*last, declaration));
            if !applies || value::is_redundant(declaration, active) {
                continue;
            }
            let (css, chrome) = if property == "fillLayers" {
                let part = |name: &str| computed[name].as_str();
                let pattern = part("backgroundImage")
                    .zip(part("backgroundSize"))
                    .map(|(image, size)| format!("{image}\n{size}"));
                ("backgroundImage+backgroundSize", Value::from(pattern))
            } else {
                let css = value::css_property(property);
                (css, computed[css].clone())
            };
            let mut row = self.row(index, property, confidence);
            set(&mut row, "cssProperty", css);
            set(&mut row, "dui", declaration["value"].clone());
            set(&mut row, "chrome", chrome.clone());
            let unproven = self.unproven(declaration);
            if !unproven.is_empty() {
                let reason = format!(
                    "font face screen applicability is unknown or absent for {}",
                    unproven.join(", ")
                );
                self.rows
                    .push(finish(row, Outcome::Unresolved(Some(&reason))));
                continue;
            }
            let expected = value::expected(self.screen, node, declaration);
            let outcome = match (&expected, chrome.as_str()) {
                (Expected::Unresolved, _) => {
                    Outcome::Unresolved(declaration["value"]["reason"].as_str())
                }
                (Expected::NotComparable(reason), _) => Outcome::NotComparable(reason),
                (Expected::Value(_), None) => Outcome::NotComparable("unsupported comparison"),
                (Expected::Value(expected), Some(chrome)) => {
                    if compare::matches(expected, chrome, property) {
                        Outcome::Match(expected)
                    } else {
                        Outcome::Wrong(expected, None)
                    }
                }
            };
            self.rows.push(finish(row, outcome));
        }
    }

    fn unproven(&self, declaration: &Value) -> Vec<String> {
        let value = &declaration["value"];
        match value["value"].as_str() {
            Some(families)
                if declaration["property"] == "fontFamily" && value["kind"] == "keyword" =>
            {
                compare::family_names(families)
                    .into_iter()
                    .filter(|family| self.unproven_families.contains(family))
                    .collect()
            }
            Some(_) | None => Vec::new(),
        }
    }

    /// Leftover elements pair only under a parent that is already paired with this Chrome
    /// element's parent. Without that structural anchor the pair is an unrelated leftover
    /// (for example a reference that settled on another screen), not evidence.
    fn hidden_leftovers(&mut self) {
        let left: Vec<_> = (0..self.audited.len())
            .filter(|index| !self.paired.contains_key(&self.audited[*index]))
            .collect();
        let nodes: Vec<_> = left.iter().map(|index| self.audited[*index]).collect();
        let alignment = align(
            &elements(self.screen.nodes, &nodes),
            &chrome_elements(&self.hidden),
            self.alignment.mode,
        );
        for pair in alignment.pairs.iter().filter(|pair| pair.tag_match) {
            let (node, dom) = (nodes[pair.model_index], self.hidden[pair.chrome_index]);
            let model_parent = self.screen.nodes[node].parent;
            let own = chrome_identity(dom);
            let anchor = self.parents.get(&own).map(|parent| chrome_identity(parent));
            let known = model_parent.and_then(|parent| self.paired.get(&parent));
            if anchor.is_none() || known != anchor.as_ref() {
                continue;
            }
            self.paired.insert(node, own);
            self.visibility(left[pair.model_index], dom, pair.confidence);
        }
    }

    /// Chrome paints the live IDL state of a form control (value, checkedness, selectedness),
    /// which content attributes do not carry. A reference that records it is compared with the
    /// state an executed model observed. References without that evidence add no rows.
    fn control(&mut self, pair: &Pair) {
        let Some(control) = self.drawn[pair.chrome_index]["control"].as_object() else {
            return;
        };
        let props = &self.screen.nodes[self.audited[pair.model_index]].value["props"];
        for (field, prop) in CONTROL_STATE {
            let Some(state) = control.get(field) else {
                continue;
            };
            let state = if state.is_null() {
                "null".to_owned()
            } else {
                js::text(state)
            };
            let property = format!("control.{field}");
            let mut row = self.row(pair.model_index, &property, pair.confidence);
            set(&mut row, "chrome", state.as_str());
            let observed = literal(&props[prop]).and_then(Value::as_str);
            set(&mut row, "dui", observed.unwrap_or("unresolved"));
            let outcome = match observed {
                None => Outcome::Unresolved(Some(
                    "form-control state was not observed: the model has no executed settled DOM",
                )),
                Some(observed) if observed == state => Outcome::Match(observed),
                Some(observed) => Outcome::Wrong(observed, Some("form-control state mismatch")),
            };
            self.rows.push(finish(row, outcome));
        }
    }

    /// Take the rows that are no evidence out of the comparison: every row of an unverified
    /// screen, else those a reference without a recorded clock and seed cannot decide.
    pub fn exclude(&mut self, reference: &Reference) -> Option<&'static Unverified> {
        let exclude = |row: &mut Row, reason: String| {
            let outcome = row.insert("outcome".to_owned(), "unverified".into());
            set(row, "outcomeIfVerified", outcome.unwrap_or_default());
            set(row, "reason", reason);
            row.remove("comparedValue");
        };
        let unverified = unverified::of_screen(self.model, self.screen.nodes);
        if let Some(unverified) = unverified {
            for row in &mut self.rows {
                exclude(row, unverified.reason.to_owned());
            }
        } else if reference.is_legacy() {
            let marked = |index: usize| {
                let chain = self.screen.chain(self.audited[index]);
                determinism::marked(chain.map(|node| self.screen.nodes[node].value))
            };
            let any_marked = (0..self.audited.len()).any(|index| marked(index).is_some());
            let executed = if any_marked {
                None
            } else {
                determinism::executed(self.model)
            };
            for row in &mut self.rows {
                let index = row["elementIndex"].as_u64().unwrap_or_default();
                let dependency = marked(usize::try_from(index).unwrap_or_default()).or(executed);
                if let Some(dependency) = dependency {
                    exclude(row, dependency.exclusion());
                    set(row, "exclusion", "legacy-unseeded-reference");
                }
            }
        }
        unverified
    }

    pub fn with_outcome(&self, outcome: &str) -> Vec<&Row> {
        self.rows
            .iter()
            .filter(|row| row["outcome"] == outcome)
            .collect()
    }

    pub fn evidence_missing(&self) -> usize {
        self.with_outcome("unresolved")
            .into_iter()
            .filter(|row| row.get("reason").is_some_and(|why| why == EVIDENCE_MISSING))
            .count()
    }
}
