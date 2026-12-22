//! Finds the rules whose subject can match an element without matching the whole selector.

use super::element_tree::{
    ElementRecord, ElementTree, MAX_SELECTOR_DEPTH, OpenClassRow, SubjectIndex,
};
use super::evidence::{ClassEvidence, Tri};
use super::identity::shared_reasons;
use super::rule_state::{class_only_subject, rule_state_uncached};
use crate::cascade::selectors::state::attr_state;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

impl SubjectIndex {
    pub(super) fn new(table: &sm::BuiltCssCascade) -> Self {
        let mut index = Self {
            open_rows: Default::default(),
            unconditional: Vec::new(),
            by_class: BTreeMap::new(),
            generated: BTreeMap::new(),
        };
        for (position, rule) in table.rules.iter().enumerate() {
            if dui_css::rule_targets_pseudo_element(rule) {
                continue;
            }
            if let Some(tag) = super::generated_tags::subject_tag(rule) {
                index.generated.entry(tag).or_default().push(position);
                continue;
            }
            match rule
                .selector_ast
                .compounds
                .last()
                .and_then(|c| c.classes.first())
            {
                Some(class) => index
                    .by_class
                    .entry(class.clone())
                    .or_default()
                    .push(position),
                None => index.unconditional.push(position),
            }
        }
        index
    }

    pub(super) fn shared_open_row(
        &self,
        table: &sm::BuiltCssCascade,
        tree: &ElementTree,
        element: usize,
        viewport: Option<Viewport>,
        color_scheme: Option<sm::ColorScheme>,
    ) -> Option<&OpenClassRow> {
        let record = tree.element(element);
        if !matches!(&record.classes, ClassEvidence::PartiallyKnown(known) if known.is_empty()) {
            return None;
        }
        let row = self.open_rows[usize::from(record.attrs_open)].get_or_init(|| {
            let states = table
                .rules
                .iter()
                .enumerate()
                .map(|(position, rule)| {
                    if !class_only_subject(rule) {
                        return None;
                    }
                    let (state, reasons) = rule_state_uncached(
                        rule,
                        position,
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                    );
                    Some((state, shared_reasons(reasons)))
                })
                .collect();
            OpenClassRow {
                viewport,
                color_scheme,
                states,
            }
        });
        (row.viewport == viewport && row.color_scheme == color_scheme).then_some(row)
    }

    pub(super) fn candidates(&self, record: &ElementRecord) -> Option<Vec<usize>> {
        if super::generated_tags::is_generated(&record.tag) {
            return Some(
                self.generated
                    .get(record.tag.as_str())
                    .cloned()
                    .unwrap_or_default(),
            );
        }
        let (yes, maybe) = match &record.classes {
            ClassEvidence::Closed(names) => (names, None),
            ClassEvidence::Finite { yes, maybe } => (yes, Some(maybe)),
            ClassEvidence::PartiallyKnown(_) => return None,
        };
        let mut indices = self.unconditional.clone();
        for class in yes.iter().chain(
            maybe
                .into_iter()
                .flatten()
                .filter(|name| !yes.contains(*name)),
        ) {
            if let Some(bucket) = self.by_class.get(class) {
                indices.extend_from_slice(bucket);
            }
        }
        // State rows are searched by rule index. Keep source order across buckets.
        indices.sort_unstable();
        Some(indices)
    }
}

pub(super) fn rightmost_positive_definitely_no(
    rule: &sm::BuiltCssRule,
    tree: &ElementTree,
    element: usize,
) -> bool {
    // match_complex starts at zero and calls match_compound one level deeper.
    let selector = &rule.selector_ast;
    if subject_mismatch(selector, tree, element, 1) {
        return true;
    }
    // The full matcher first checks the left compound at depth one too.
    // Unknown sibling positions must still reach the structural matcher.
    let Some(left) = selector.compounds.iter().rev().nth(1) else {
        return false;
    };
    let parent = tree.element(element).parent;
    let impossible = |index| compound_mismatch(left, tree, index, 1);
    match selector.combinators.get(selector.compounds.len() - 2) {
        Some(sm::CssCombinator::Child) => parent.is_none_or(impossible),
        Some(sm::CssCombinator::Descendant) => {
            std::iter::successors(parent, |&i| tree.element(i).parent).all(impossible)
        }
        Some(sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling) | None => {
            false
        }
    }
}

// Reject only when a required compound is impossible. A positive list is a
// disjunction on the same subject, so *all* alternatives must fail. Negation
// and relative selectors (:has) belong to the full matcher.
pub(super) fn subject_mismatch(
    selector: &sm::CssSelectorAst,
    tree: &ElementTree,
    element: usize,
    compound_depth: usize,
) -> bool {
    if compound_depth > MAX_SELECTOR_DEPTH {
        return false;
    }
    selector
        .compounds
        .last()
        .is_some_and(|compound| compound_mismatch(compound, tree, element, compound_depth))
}

fn compound_mismatch(
    compound: &sm::CssSelectorCompound,
    tree: &ElementTree,
    element: usize,
    compound_depth: usize,
) -> bool {
    let record = tree.element(element);
    if super::generated_tags::compound_excluded(compound, &record.tag) {
        return true;
    }
    if let Some(tag) = &compound.tag
        && &record.tag != tag
        && !record.opaque_component
    {
        return true;
    }
    if compound
        .classes
        .iter()
        .any(|class| record.classes.contains(class) == Tri::No)
    {
        return true;
    }
    for id in &compound.ids {
        let state = attr_state(
            record,
            &sm::CssAttributeSelector {
                name: "id".into(),
                operator: Some(sm::CssAttributeOperator::Equals),
                value: Some(id.clone()),
                case_insensitive: false,
            },
        );
        if state == Tri::No {
            return true;
        }
    }
    if compound
        .attributes
        .iter()
        .any(|attribute| attr_state(record, attribute) == Tri::No)
    {
        return true;
    }
    // The nested compound is reached via match_pseudo and match_complex.
    compound.pseudo_classes.iter().any(|pseudo| {
        matches!(pseudo.name.as_str(), "is" | "where")
            && !pseudo.selectors.is_empty()
            && pseudo
                .selectors
                .iter()
                .all(|branch| subject_mismatch(branch, tree, element, compound_depth + 3))
    })
}
