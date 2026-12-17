//! Literal generated text belongs to the originating box. Never insert a DOM
//! child: that would change :empty, sibling paths and the source text inventory.
use super::{
    ClassEvidence, ElementTree, Rank, Tri, Viewport, contribution, rank, rule_state_uncached, sm,
    subject_mismatch,
};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// Index by a required class in the subject. Icon fonts frequently ship
/// thousands of rules even when a page uses just a handful of glyphs.
#[derive(Default)]
struct Index<'a> {
    common: Vec<Candidate>,
    classes: BTreeMap<&'a str, Vec<Candidate>>,
}

// A broad selector may match every host. Prepare its owner at most once,
// and avoid copying rules for unused icon classes.
struct Candidate {
    rule_index: usize,
    owner: OnceCell<Option<Box<sm::BuiltCssRule>>>,
}

fn owner_rule(rule: &sm::BuiltCssRule) -> Option<Box<sm::BuiltCssRule>> {
    let mut owner = rule.clone();
    owner.declarations.clear();
    let subject = owner.selector_ast.compounds.last_mut()?;
    let pseudo = subject.pseudo_classes.pop()?;
    if side(&pseudo.name).is_none()
        || pseudo.argument.is_some()
        || dui_css::rule_targets_pseudo_element(&owner)
        || owner.selector_ast.parse_error
    {
        return None;
    }
    Some(Box::new(owner))
}

fn side(name: &str) -> Option<usize> {
    match name {
        "before" => Some(0),
        "after" => Some(1),
        _ => None,
    }
}

struct Query<'a> {
    table: &'a sm::BuiltCssCascade,
    tree: &'a ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
    index: [Index<'a>; 2],
    properties: BTreeSet<String>,
}

impl Query<'_> {
    fn resolve(&self, element: usize, index: &Index<'_>) -> Option<sm::GeneratedString> {
        let record = self.tree.element(element);
        let classes = match &record.classes {
            ClassEvidence::Closed(classes) => classes,
            ClassEvidence::Finite { yes, maybe } if maybe.is_empty() => yes,
            ClassEvidence::Finite { .. } | ClassEvidence::PartiallyKnown(_) => return None,
        };
        let rules = index.common.iter().chain(
            classes
                .iter()
                .filter_map(|name| index.classes.get(name.as_str()))
                .flatten(),
        );
        let mut winner: Option<(Rank, &sm::StyleValue, &sm::Location)> = None;
        for candidate in rules {
            let i = candidate.rule_index;
            let rule = &self.table.rules[i];
            if subject_mismatch(&rule.selector_ast, self.tree, element, 0) {
                continue;
            }
            // Test the originating element, but rank the original selector.
            // Keep these selector-cache identities separate from host rules.
            let owner = candidate.owner.get_or_init(|| owner_rule(rule)).as_ref()?;
            let state = rule_state_uncached(
                owner,
                self.table.rules.len() + i,
                self.table,
                self.tree,
                element,
                self.viewport,
                self.scheme,
            )
            .0;
            if state == Tri::No {
                continue;
            }
            // With a separate box or font, inherited inline text alone would
            // be misleading. Box sizing has no effect on an auto inline box.
            if state != Tri::Yes
                || rule
                    .declarations
                    .iter()
                    .any(|d| !matches!(d.css_property.as_str(), "content" | "box-sizing"))
            {
                return None;
            }
            if !rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content")
            {
                continue;
            }
            let candidate = contribution(rule, &self.properties, None)?;
            let priority = rank(self.table, rule, &candidate);
            let value = &rule.declarations[candidate.declaration_index]
                .longhands
                .iter()
                .find(|l| l.css_property == "content")?
                .value;
            if winner.as_ref().is_none_or(|(best, _, _)| priority > *best) {
                winner = Some((priority, value, &candidate.from.location));
            }
        }
        let (_, sm::StyleValue::Unresolved { text, .. }, location) = winner? else {
            return None;
        };
        Some(sm::GeneratedString {
            text: dui_css::syntax::literal_content(text)?,
            location: location.clone(),
        })
    }

    fn visit(&self, node: &mut sm::Node) {
        if let sm::Node::Element(host) = node
            && let Some(&idx) = self.tree.by_id.get(&host.id)
        {
            let record = self.tree.element(idx);
            if !record.svg_namespace
                && !record.opaque_component
                && matches!(
                    record.tag.as_str(),
                    "i" | "span"
                        | "b"
                        | "em"
                        | "a"
                        | "strong"
                        | "small"
                        | "div"
                        | "p"
                        | "label"
                        | "button"
                        | "li"
                )
            {
                let before = self.resolve(idx, &self.index[0]);
                let after = self.resolve(idx, &self.index[1]);
                if before.is_some() || after.is_some() {
                    host.generated_text = Some(Box::new(sm::GeneratedText { before, after }));
                }
            }
        }
        for child in node.children_mut() {
            self.visit(child);
        }
    }
}

pub(super) fn apply(
    root: &mut sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    scheme: Option<sm::ColorScheme>,
) {
    let mut index = [Index::default(), Index::default()];
    let mut has_content = false;
    for (i, rule) in table.rules.iter().enumerate() {
        let Some(subject) = rule.selector_ast.compounds.last() else {
            continue;
        };
        for pseudo in &subject.pseudo_classes {
            let Some(slot) = side(&pseudo.name) else {
                continue;
            };
            if rule
                .declarations
                .iter()
                .all(|d| d.css_property == "box-sizing")
            {
                continue;
            }
            has_content |= rule
                .declarations
                .iter()
                .any(|d| d.css_property == "content");
            let candidate = Candidate {
                rule_index: i,
                owner: OnceCell::new(),
            };
            if let Some(name) = subject.classes.first() {
                index[slot].classes.entry(name).or_default().push(candidate);
            } else {
                index[slot].common.push(candidate);
            }
        }
    }
    if has_content {
        Query {
            table,
            tree,
            viewport,
            scheme,
            index,
            properties: BTreeSet::from(["content".into()]),
        }
        .visit(root);
    }
}
