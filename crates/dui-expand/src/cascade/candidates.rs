//! The rules that may decide a property and the names they may set it under.

use super::evidence::CandidateRuleIds;
use super::rule_lookup::CandidateRuleIdIter;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(super) struct Candidates<'a> {
    pub(super) rule_ids: &'a [String],
    /// Identity of an interned rule list, the key of its cached rule indices.
    pub(super) cache_key: Option<usize>,
    /// Rules that join `rule_ids`, for a shorthand that competes with the property.
    pub(super) extra_rule_ids: Option<&'a BTreeSet<String>>,
    pub(super) css_properties: &'a BTreeSet<String>,
    pub(super) shorthand_alias: Option<&'a str>,
}

impl<'a> Candidates<'a> {
    pub(super) fn listed(rule_ids: &'a [String], css_properties: &'a BTreeSet<String>) -> Self {
        Self {
            rule_ids,
            cache_key: None,
            extra_rule_ids: None,
            css_properties,
            shorthand_alias: None,
        }
    }

    pub(super) fn interned(
        rule_ids: &'a CandidateRuleIds,
        css_properties: &'a BTreeSet<String>,
    ) -> Self {
        Self {
            cache_key: Some(rule_ids.identity),
            ..Self::listed(rule_ids, css_properties)
        }
    }

    pub(super) fn also_written_as(self, shorthand: &'a str) -> Self {
        Self {
            shorthand_alias: Some(shorthand),
            ..self
        }
    }

    /// Every rule id once, in the order `cache_key` indexes when nothing joins the list.
    pub(super) fn ordered_rule_ids(self) -> CandidateRuleIdIter<'a> {
        match self.extra_rule_ids {
            Some(extra) => {
                let merged: BTreeSet<_> = self
                    .rule_ids
                    .iter()
                    .chain(extra)
                    .map(String::as_str)
                    .collect();
                CandidateRuleIdIter::Merged(merged.into_iter().collect::<Vec<_>>().into_iter())
            }
            None => CandidateRuleIdIter::Direct(self.rule_ids.iter()),
        }
    }
}
