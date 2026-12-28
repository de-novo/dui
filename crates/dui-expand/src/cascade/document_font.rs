//! The rem basis established by the selected, executed document.

use super::{BuiltCssCascadeReport, value_text::css_wide_keyword_name};
use dui_core::source_model as sm;

fn only<T>(mut entries: impl Iterator<Item = T>) -> Option<T> {
    let item = entries.next()?;
    entries.next().is_none().then_some(item)
}

/// Keep the input and result of the document's font calculation together
/// until publication. Neither a later rewrite nor a serialized report can
/// supply a new measurement.
pub(crate) struct DocumentFont {
    declared: sm::StyleValue,
    size: sm::FontSizeEvidence,
}

fn html_font(root: &sm::Node) -> Option<(&sm::Element, &sm::StyleDeclaration)> {
    let sm::Node::Element(html) = root else {
        return None;
    };
    if !html.tag.eq_ignore_ascii_case("html") {
        return None;
    }
    let style = only(
        html.style
            .iter()
            .filter(|s| s.property == sm::StyleProperty::FontSize),
    )?;
    if style.from.syntax != sm::StyleSyntax::Stylesheet
        || style.cascade.is_some()
        || style.when.is_some()
        || style.provenance == Some(sm::StyleDeclarationProvenance::Inherited)
    {
        return None;
    }
    Some((html, style))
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

impl DocumentFont {
    /// Read the actual declaration before inheritance computes keywords and math.
    pub(super) fn declaration(root: &sm::Node) -> Option<sm::StyleValue> {
        let (_, style) = html_font(root)?;
        if css_wide_keyword_name(&style.value).is_some() {
            return None;
        }
        let positive_length = matches!(style.value,
            sm::StyleValue::Length { value, .. } if value.is_finite() && value > 0.0);
        let computed = matches!(
            style.value,
            sm::StyleValue::Keyword { .. } | sm::StyleValue::LengthExpression { .. }
        );
        (positive_length || computed).then(|| style.value.clone())
    }

    pub(super) fn measured(root: &sm::Node, declared: sm::StyleValue) -> Option<Self> {
        let (_, style) = html_font(root)?;
        let size = style.font_size_evidence?;
        if !size.specified_px.is_finite()
            || size.specified_px <= 0.0
            || !size.computed_px.is_finite()
            || size.computed_px < size.specified_px
        {
            return None;
        }
        Some(Self { declared, size })
    }

    /// Relative lengths keep their spelling. Keywords and calculations are
    /// rewritten to the computed pixel size, including any font minimum.
    fn agrees(&self, style: &sm::StyleDeclaration) -> bool {
        if style.font_size_evidence != Some(self.size) {
            return false;
        }
        if let sm::StyleValue::Length { value, unit } = self.declared {
            return style.value == self.declared
                && (unit != sm::LengthUnit::Px || value == self.size.specified_px);
        }
        matches!(
            self.declared,
            sm::StyleValue::Keyword { .. } | sm::StyleValue::LengthExpression { .. }
        ) && style.value
            == sm::StyleValue::Length {
                value: self.size.computed_px,
                unit: sm::LengthUnit::Px,
            }
    }

    pub(crate) fn verified_size(
        &self,
        output: &sm::SourceModel,
        report: &BuiltCssCascadeReport,
    ) -> Option<f64> {
        if report.unknown_sheet_count != Some(0) || report.style_evidence_missing != 0 {
            return None;
        }
        let [component] = output.components.as_slice() else {
            return None;
        };
        let (html, style) = html_font(&component.root)?;
        if !self.agrees(style)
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
        let rule = winning_rule(output, report, html)?;
        rule.declarations
            .iter()
            .any(|source| {
                source.from == style.from
                    && source
                        .longhands
                        .iter()
                        .any(|item| item.css_property == "font-size" && item.value == self.declared)
            })
            .then_some(self.size.specified_px)
    }
}
