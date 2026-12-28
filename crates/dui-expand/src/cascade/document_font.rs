//! The rem basis established by the selected, executed document.

use super::{BuiltCssCascadeReport, value_text::css_wide_keyword_name};
use dui_core::source_model as sm;

fn only<T>(mut entries: impl Iterator<Item = T>) -> Option<T> {
    let item = entries.next()?;
    entries.next().is_none().then_some(item)
}

/// Inheritance leaves relative lengths as written. A 25% root can carry a
/// specified size of 4px and a computed size of 6px after font minimums.
fn specified_size(style: &sm::StyleDeclaration) -> Option<f64> {
    if style.from.syntax != sm::StyleSyntax::Stylesheet
        || style.cascade.is_some()
        || style.when.is_some()
        || style.provenance == Some(sm::StyleDeclarationProvenance::Inherited)
    {
        return None;
    }
    let sm::StyleValue::Length { value, unit } = style.value else {
        return None;
    };
    let font = style.font_size_evidence?;
    if !font.specified_px.is_finite()
        || font.specified_px <= 0.0
        || !font.computed_px.is_finite()
        || font.computed_px < font.specified_px
        || !value.is_finite()
        || value <= 0.0
    {
        return None;
    }
    if unit == sm::LengthUnit::Px && value != font.specified_px && value != font.computed_px {
        return None;
    }
    Some(font.specified_px)
}

/// A relative length survives in the final declaration. Only keywords and
/// calculations can be rewritten to pixels during font inheritance.
fn matches_source(source: &sm::StyleValue, style: &sm::StyleValue, specified: f64) -> bool {
    if let sm::StyleValue::Length {
        value,
        unit: sm::LengthUnit::Px,
    } = source
    {
        return source == style && *value == specified;
    }
    if css_wide_keyword_name(source).is_some() {
        return false;
    }
    source == style
        || (matches!(
            source,
            sm::StyleValue::Keyword { .. } | sm::StyleValue::LengthExpression { .. }
        ) && matches!(
            style,
            sm::StyleValue::Length {
                unit: sm::LengthUnit::Px,
                ..
            }
        ))
}

fn winning_rule<'a>(
    output: &'a sm::SourceModel,
    report: &BuiltCssCascadeReport,
    html: &sm::Element,
) -> Option<&'a sm::BuiltCssRule> {
    let row = only(
        report
            .rows
            .iter()
            .filter(|row| row.node_id == html.id && row.property == sm::StyleProperty::FontSize),
    )?;
    if row.outcome != "winner" || row.css_property != "font-size" || !row.reasons.is_empty() {
        return None;
    }
    let id = row.rule_id.as_deref().filter(|id| !id.is_empty())?;
    let rule = only(
        output
            .built_css_cascade
            .as_ref()?
            .rules
            .iter()
            .filter(|rule| rule.id == id),
    )?;
    rule.match_limits.is_empty().then_some(rule)
}

/// The early, definition-local pass can leave the root size open. The settled
/// cascade can then prove it on the document element. UA defaults have the same
/// numeric representation, so require both the winner and its author source.
pub(crate) fn executed_root_font_size(
    output: &sm::SourceModel,
    report: &BuiltCssCascadeReport,
) -> Option<f64> {
    if report.unknown_sheet_count != Some(0) || report.style_evidence_missing != 0 {
        return None;
    }
    let [component] = output.components.as_slice() else {
        return None;
    };
    let sm::Node::Element(html) = &component.root else {
        return None;
    };
    if !html.tag.eq_ignore_ascii_case("html")
        || output.animations.iter().any(|animation| {
            animation.target == html.id
                && (animation.keyframes.is_some()
                    || animation
                        .tracks
                        .iter()
                        .any(|track| track.property == sm::StyleProperty::FontSize))
        })
    {
        return None;
    }
    let style = only(
        html.style
            .iter()
            .filter(|s| s.property == sm::StyleProperty::FontSize),
    )?;
    let specified = specified_size(style)?;
    let rule = winning_rule(output, report, html)?;
    rule.declarations
        .iter()
        .any(|source| {
            source.from == style.from
                && source.longhands.iter().any(|item| {
                    item.css_property == "font-size"
                        && matches_source(&item.value, &style.value, specified)
                })
        })
        .then_some(specified)
}
