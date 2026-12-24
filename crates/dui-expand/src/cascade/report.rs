//! The report of one cascade pass and the reasons it gives for values it leaves open.

use super::evidence::Decision;
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const CASCADE_REASON: &str = "Cannot prove the winning built CSS cascade";

pub(super) const UNREADABLE_STYLESHEET_REASON: &str = "unreadable stylesheet: an author stylesheet whose rules could not be read may override this value";

pub(super) const FONT_WEIGHT_CSS_PROPERTY: &str = "font-weight";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssCascadeReport {
    /// Unknown sheets that could apply in this expansion. Absent in older
    /// reports and when the selected screen lacks style evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown_sheet_count: Option<usize>,
    pub decided_winner: u64,
    pub decided_absent: u64,
    pub still_unresolved: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub style_evidence_missing: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub time_dependent: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub still_unresolved_by_reason: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unmodeled_winners_by_property: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub elements_degraded_by_unmodeled: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<BuiltCssCascadeRowReport>,
    /// Layout-affecting container rules whose match remains undecided, keyed by element id.
    /// Layout proof uses this to keep the container-containment guard only where a rule can
    /// still change the subtree; empty means every potentially matching rule was decided.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub undecided_container_rules: BTreeMap<String, Vec<BuiltCssUndecidedContainerRule>>,
    /// Elements whose before/after/marker generated content can contain a
    /// quote keyword in this expansion. This is negative-proof evidence only:
    /// absence from the set never asserts what text the pseudo-element draws.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub possible_quote_content_elements: BTreeSet<String>,
    /// Generated-content pseudo matching or content-value evidence was not
    /// complete enough to rule quote keywords out. Layout must not discharge
    /// `quotes` from this report in that state.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quote_content_unknown: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssUndecidedContainerRule {
    pub rule_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
    /// Query containers whose content-box inline sizes this rule is still waiting for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting_container_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltCssCascadeRowReport {
    pub node_id: String,
    pub property: sm::StyleProperty,
    pub css_property: String,
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<String>,
    /// Definition-local blockers recorded by extraction for this declaration.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incompleteness: Vec<sm::BuiltCssCascadeIncompleteness>,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

pub(super) type CascadeDecisionItem = (usize, sm::StyleProperty, String, Decision);

/// The report rows of one pass, with the counts and the reasons they add up to.
#[derive(Default)]
pub(super) struct DecisionLog {
    pub(super) rows: Vec<BuiltCssCascadeRowReport>,
    pub(super) winners: u64,
    pub(super) absent: u64,
    pub(super) unresolved: u64,
    pub(super) unresolved_by_reason: BTreeMap<String, u64>,
}

impl DecisionLog {
    pub(super) fn record(
        &mut self,
        node_id: &str,
        property: sm::StyleProperty,
        reference: &sm::BuiltCssCascadeReference,
        decision: &Decision,
    ) {
        let (outcome, rule_id, reasons) = match decision {
            Decision::Winner { rule_id, .. } => {
                self.winners += 1;
                ("winner", Some(rule_id.clone()), Vec::new())
            }
            Decision::Absent => {
                self.absent += 1;
                ("absent", None, Vec::new())
            }
            Decision::Unresolved {
                reason, reasons, ..
            } => {
                self.count_unresolved(reason);
                ("unresolved", None, reasons.clone())
            }
        };
        self.rows.push(BuiltCssCascadeRowReport {
            node_id: node_id.to_owned(),
            property,
            css_property: reference.css_property.clone(),
            outcome: outcome.to_owned(),
            rule_id,
            reasons,
            incompleteness: reference.incompleteness.clone(),
        });
    }

    pub(super) fn count_unresolved(&mut self, reason: &str) {
        self.unresolved += 1;
        *self
            .unresolved_by_reason
            .entry(reason.to_owned())
            .or_insert(0) += 1;
    }
}
