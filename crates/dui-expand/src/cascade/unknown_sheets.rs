//! Stylesheets that could not be read and may override a decision.

use super::evidence::{Decision, Tri};
use super::media::media_state;
use super::report::UNREADABLE_STYLESHEET_REASON;
use super::rule_lookup::rule_by_id;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// Unknown sheets that may contribute rules in this media environment. A sheet is
/// bounded out only by a media condition proven false; an unproven condition keeps it.
pub(super) fn applicable_unknown_sheets(
    table: &sm::BuiltCssCascade,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Vec<&sm::BuiltCssUnknownSheet> {
    table
        .unknown_sheets
        .iter()
        .filter(|sheet| {
            sheet
                .when
                .iter()
                .all(|condition| media_state(condition, viewport, color_scheme).0 != Tri::No)
        })
        .collect()
}

/// Per-sheet detail. It shares the primary reason's prefix and sorts after it, so a
/// consumer that keeps the first sorted reason still reports the primary one.
fn unknown_sheet_reason(sheet: &sm::BuiltCssUnknownSheet) -> String {
    match &sheet.href {
        Some(href) => format!(
            "unreadable stylesheet: document position {} ({href}): {}",
            sheet.position, sheet.reason
        ),
        None => format!(
            "unreadable stylesheet: document position {}: {}",
            sheet.position, sheet.reason
        ),
    }
}

/// Unknown author rules can use any selector specificity, any cascade layer and
/// `!important`, so they can outrank every author declaration, element-attached
/// normal declarations and presentation hints. Only the user-agent important band
/// sits above every author declaration (CSS Cascade 5 §6.2, origin and importance),
/// so those winners stay proven. Document position never bounds unknown rules: an
/// earlier sheet can still win by specificity, importance or an earlier important
/// layer.
fn unknown_sheet_could_override(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    decision: &Decision,
) -> bool {
    let Decision::Winner { rule_id, from, .. } = decision else {
        return false;
    };
    !(from.syntax == sm::StyleSyntax::UserAgent
        && rule_by_id(table, table_id, rule_id).is_some_and(|rule| rule.important))
}

pub(super) fn unknown_sheet_unresolved(sheets: &[&sm::BuiltCssUnknownSheet]) -> Decision {
    let mut reasons: Vec<String> = sheets
        .iter()
        .map(|sheet| unknown_sheet_reason(sheet))
        .collect();
    reasons.sort();
    reasons.dedup();
    reasons.insert(0, UNREADABLE_STYLESHEET_REASON.into());
    Decision::Unresolved {
        reason: UNREADABLE_STYLESHEET_REASON.into(),
        reasons,
        winner_from: None,
    }
}

pub(super) fn degrade_unknown_sheet_decision(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    decision: Decision,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Decision {
    if table.unknown_sheets.is_empty() || !unknown_sheet_could_override(table, table_id, &decision)
    {
        return decision;
    }
    let sheets = applicable_unknown_sheets(table, viewport, color_scheme);
    if sheets.is_empty() {
        return decision;
    }
    unknown_sheet_unresolved(&sheets)
}
