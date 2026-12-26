//! Decides one longhand on one element: the winning declaration, its custom properties and
//! its css-wide keyword.

use super::cache::FILL_LONGHAND_DECISION_CACHE;
use super::candidates::Candidates;
use super::contribution::contribution;
use super::css_wide::{
    Declared, css_initial_decision, css_property_inherited, explicit_inherit_decision,
    unresolved_css_wide_decision,
};
use super::decide_simple::decide_after_rollback;
use super::element_context::element_context_id;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{CandidateRuleIds, CascadeRollback, Decision};
use super::precedence::{cascade_layer_order_position, rule_is_user_agent};
use super::property_names::cascade_css_property_id;
use super::rule_lookup::{inferred_candidate_rule_ids, rule_by_id, singleton};
use super::value_text::css_wide_keyword_name;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

const ROLLBACK_LIMIT: u8 = 32;

#[derive(Clone, Copy)]
pub(super) struct Longhand<'a> {
    pub(super) ctx: ElementCascadeCtx<'a>,
    pub(super) candidates: Candidates<'a>,
    pub(super) property: sm::StyleProperty,
    pub(super) css_property: &'a str,
}

pub(super) fn decide_longhand(
    ctx: ElementCascadeCtx<'_>,
    rule_ids: &CandidateRuleIds,
    property: sm::StyleProperty,
    css_property: &str,
) -> Decision {
    Longhand {
        ctx,
        candidates: Candidates::interned(rule_ids, &singleton(css_property)),
        property,
        css_property,
    }
    .decide()
}

/// A position pair competes with each axis independently at its original cascade rank.
pub(super) fn decide_position_axis(
    ctx: ElementCascadeCtx<'_>,
    rule_ids: &CandidateRuleIds,
    property: sm::StyleProperty,
    css_property: &str,
    shorthand: &str,
) -> Decision {
    let shorthand_rule_ids =
        inferred_candidate_rule_ids(ctx.table, ctx.tree.table_identity, shorthand)
            .iter()
            .cloned()
            .collect();
    let properties = BTreeSet::from([css_property.to_owned(), shorthand.to_owned()]);
    let candidates = Candidates {
        extra_rule_ids: Some(&shorthand_rule_ids),
        ..Candidates::listed(rule_ids, &properties)
    };
    Longhand {
        ctx,
        candidates,
        property,
        css_property,
    }
    .decide()
}

/// The decision of one longhand that composes with others into layers or a border image.
/// The CSS property is part of the key, so mask and background longhands never meet.
pub(super) fn cached_part_decision(
    ctx: ElementCascadeCtx<'_>,
    css_property: &str,
    decide: impl FnOnce(&CandidateRuleIds) -> Decision,
) -> Decision {
    let rule_ids = inferred_candidate_rule_ids(ctx.table, ctx.tree.table_identity, css_property);
    if rule_ids.is_empty() {
        return Decision::Absent;
    }
    let key = (
        ctx.tree.table_identity,
        element_context_id(ctx),
        cascade_css_property_id(css_property),
    );
    if let Some(cached) =
        FILL_LONGHAND_DECISION_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    let decision = decide(&rule_ids);
    FILL_LONGHAND_DECISION_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, decision.clone());
    });
    decision
}

impl Longhand<'_> {
    pub(super) fn decide(self) -> Decision {
        self.resolve(self.ctx.decide_simple(self.candidates))
    }

    pub(super) fn resolve(self, decision: Decision) -> Decision {
        self.resolve_keyword(self.substitute(decision))
    }

    pub(super) fn resolve_keyword(self, decision: Decision) -> Decision {
        self.resolve_keyword_after(decision, 0)
    }

    fn substitute(self, decision: Decision) -> Decision {
        self.ctx
            .resolve_custom_properties(decision, self.property, self.candidates.css_properties)
    }

    fn has_parent(self) -> bool {
        self.ctx.tree.element(self.ctx.element).parent.is_some()
    }

    fn resolve_keyword_after(self, decision: Decision, rollbacks: u8) -> Decision {
        let Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        } = &decision
        else {
            return decision;
        };
        let Some(keyword) = css_wide_keyword_name(value) else {
            return decision;
        };
        let declared = Declared {
            from,
            rule_id,
            css_property: declaration_css_property,
        };
        match keyword {
            "inherit" if self.has_parent() => explicit_inherit_decision(declared),
            "initial" | "inherit" => css_initial_decision(self.css_property, keyword, declared),
            "unset" => self.unset(keyword, declared),
            _ => self
                .roll_back(keyword, declared, rollbacks)
                .unwrap_or_else(|reason| unresolved_css_wide_decision(reason, from.clone())),
        }
    }

    fn unset(self, keyword: &str, declared: Declared<'_>) -> Decision {
        match css_property_inherited(self.css_property) {
            Ok(true) if self.has_parent() => explicit_inherit_decision(declared),
            Ok(_) => css_initial_decision(self.css_property, keyword, declared),
            Err(reason) => unresolved_css_wide_decision(reason, declared.from.clone()),
        }
    }

    /// `revert` and `revert-layer` (CSS Cascade 5 §7.3), or why the rollback is unproven.
    fn roll_back(
        self,
        keyword: &str,
        declared: Declared<'_>,
        rollbacks: u8,
    ) -> Result<Decision, String> {
        let css_property = self.css_property;
        if rollbacks >= ROLLBACK_LIMIT {
            return Err(format!(
                "CSS-wide keyword {keyword} requires rollback beyond the proven cascade-depth limit for `{css_property}`"
            ));
        }
        let origin = self.winning_origin(declared.rule_id)?;
        if keyword == "revert" && origin.user_agent {
            // There is no earlier origin below the user-agent level in this model, so
            // reverting a user-agent declaration is exactly `unset` (CSS Cascade 5 §7.3.1).
            return Ok(self.unset(keyword, declared));
        }
        if keyword == "revert-layer" && origin.presentational {
            return Err(format!(
                "CSS-wide keyword revert-layer in a presentational hint for `{css_property}` has no cascade-layer position to roll back"
            ));
        }
        self.prove_candidate_layers()?;
        let rollback = if keyword == "revert" {
            CascadeRollback::AuthorOrigin
        } else {
            CascadeRollback::Layer {
                user_agent: origin.user_agent,
                position: origin.layer_position,
            }
        };
        Ok(
            match decide_after_rollback(self.ctx, self.candidates, Some(rollback)) {
                winner @ Decision::Winner { .. } => {
                    self.resolve_keyword_after(self.substitute(winner), rollbacks + 1)
                }
                Decision::Absent => self.unset(keyword, declared),
                Decision::Unresolved {
                    reason, reasons, ..
                } => {
                    let primary = format!(
                        "CSS-wide keyword {keyword} cannot be resolved because the rolled-back cascade value for `{css_property}` is undecidable: {reason}"
                    );
                    let mut all = vec![primary.clone()];
                    all.extend(reasons);
                    Decision::Unresolved {
                        reason: primary,
                        reasons: all,
                        winner_from: Some(declared.from.clone()),
                    }
                }
            },
        )
    }

    fn contributes(self, rule: &sm::BuiltCssRule) -> bool {
        contribution(
            rule,
            self.candidates.css_properties,
            self.candidates.shorthand_alias,
        )
        .is_some()
    }

    fn winning_origin(self, rule_id: &str) -> Result<WinningOrigin, String> {
        let table = self.ctx.table;
        let element = self.ctx.tree.element(self.ctx.element);
        let table_rule = rule_by_id(table, self.ctx.tree.table_identity, rule_id);
        let (rule, presentational) = match (table_rule, element.presentation_rule.as_deref()) {
            (Some(rule), _) => (rule, false),
            (None, Some(rule)) if rule.id == rule_id => (rule, true),
            _ => {
                return Err(format!(
                    "rollback winner rule {rule_id} is missing from the cascade table"
                ));
            }
        };
        if !self.contributes(rule) {
            return Err(format!(
                "rollback winner rule {rule_id} no longer contributes the cascaded longhand"
            ));
        }
        let layer_position = if presentational {
            0
        } else {
            cascade_layer_order_position(table, rule.layer.as_deref()).ok_or_else(|| {
                format!(
                    "rollback winner rule {rule_id} uses a cascade layer that is not defined in the built-CSS table"
                )
            })?
        };
        Ok(WinningOrigin {
            user_agent: rule_is_user_agent(rule),
            presentational,
            layer_position,
        })
    }

    fn prove_candidate_layers(self) -> Result<(), String> {
        let table = self.ctx.table;
        let rule_ids: BTreeSet<_> = self.candidates.ordered_rule_ids().collect();
        for rule_id in rule_ids {
            let Some(rule) = rule_by_id(table, self.ctx.tree.table_identity, rule_id) else {
                continue;
            };
            if let Some(layer) = rule.layer.as_deref()
                && self.contributes(rule)
                && cascade_layer_order_position(table, Some(layer)).is_none()
            {
                return Err(format!(
                    "rollback cannot compare candidate rule {rule_id} because its cascade layer `{layer}` is not defined in the built-CSS table"
                ));
            }
        }
        Ok(())
    }
}

struct WinningOrigin {
    user_agent: bool,
    presentational: bool,
    layer_position: i64,
}
