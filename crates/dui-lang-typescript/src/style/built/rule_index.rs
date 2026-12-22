//! Owns finding the rules of one property that can match an element's classes.

use super::{
    rules::Rule,
    selector_subject::{Selector, required_subject_class},
    theme_selectors::selector_theme_scope,
};
use std::collections::{BTreeMap, BTreeSet};

/// Positions of the rules of one property.
///
/// Ancestor context outside a component's own JSX is unknowable while rendering the component in
/// isolation, so contextual rules are always candidates. The subject-class index still supplies
/// the large win without hiding externally influenced cascade.
#[derive(Default)]
pub(super) struct RuleIndex {
    by_class: BTreeMap<String, Vec<usize>>,
    always: Vec<usize>,
}

impl RuleIndex {
    pub(super) fn of(rules: &[Rule<'_>], selectors: &BTreeMap<&str, Vec<Selector<'_>>>) -> Self {
        let mut index = Self::default();
        for (position, rule) in rules.iter().enumerate() {
            match required_classes(&selectors[rule.selectors]) {
                Some(classes) => {
                    for class in classes {
                        index
                            .by_class
                            .entry(class.to_owned())
                            .or_default()
                            .push(position);
                    }
                }
                None => index.always.push(position),
            }
        }
        index
    }

    /// Rules that can match an element with exactly `classes`, in source order.
    pub(super) fn candidates(&self, classes: &str) -> Vec<usize> {
        let mut candidates = self.always.clone();
        for class in classes.split_ascii_whitespace() {
            candidates.extend(self.by_class.get(class).into_iter().flatten());
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates
    }
}

/// The classes of which every selector requires one, when no selector can match without.
fn required_classes<'a>(selectors: &'a [Selector<'_>]) -> Option<BTreeSet<&'a str>> {
    selectors
        .iter()
        .map(|selector| {
            // Document-root and theme exceptions can deliberately bypass a missing subject
            // class when a property is applied. Keep those rules in the always-scanned set
            // rather than letting an index hide them.
            let bypasses_class = selector.text.starts_with("html[")
                || selector.text.starts_with(":root[")
                || selector_theme_scope(selector.text).is_some();
            (!bypasses_class)
                .then(|| required_subject_class(&selector.subject))
                .flatten()
        })
        .collect::<Option<BTreeSet<_>>>()
        .filter(|classes| !classes.is_empty())
}
