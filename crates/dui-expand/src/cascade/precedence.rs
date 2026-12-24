//! Cascade order: origin, importance, layers and rollback.

use super::contribution::{Contribution, Rank, layer_rank};
use super::evidence::CascadeRollback;
use dui_core::source_model as sm;

pub(super) fn rule_is_user_agent(rule: &sm::BuiltCssRule) -> bool {
    rule.declarations
        .first()
        .is_some_and(|declaration| declaration.from.syntax == sm::StyleSyntax::UserAgent)
}

pub(super) fn rank(
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
    contribution: &Contribution<'_>,
) -> Rank {
    let user_agent = rule_is_user_agent(rule);
    // CSS origin order, without a user origin: UA normal < author normal <
    // author important < UA important. Layer, specificity and order compete only
    // inside one origin/importance band.
    let origin_importance = match (user_agent, contribution.important) {
        (true, false) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    (
        origin_importance,
        layer_rank(table, rule.layer.as_deref(), contribution.important),
        rule.specificity,
        rule.source_order,
    )
}

pub(crate) fn cascade_layer_order_position(
    table: &sm::BuiltCssCascade,
    layer: Option<&str>,
) -> Option<i64> {
    match layer {
        Some(name) => table
            .layers
            .iter()
            .position(|layer| layer.name == name)
            .map(|position| position as i64 + 1),
        None => Some(table.layers.len() as i64 + 1),
    }
}

pub(super) fn rollback_excludes_rule(
    rollback: CascadeRollback,
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
    presentational: bool,
) -> bool {
    match rollback {
        // The model has no user-origin input. Rolling back from author origin therefore
        // removes every author declaration; user-agent declarations remain. Presentational
        // hints are author origin for `revert` (CSS Cascade 5 §7.3.1).
        CascadeRollback::AuthorOrigin => !rule_is_user_agent(rule),
        CascadeRollback::Layer {
            user_agent,
            position,
        } => {
            !presentational
                && rule_is_user_agent(rule) == user_agent
                && cascade_layer_order_position(table, rule.layer.as_deref())
                    .is_some_and(|candidate| candidate >= position)
        }
    }
}
