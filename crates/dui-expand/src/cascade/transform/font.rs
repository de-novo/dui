//! Font-size evidence for inherited transform distances. This runs before
//! layout or the general font pass, so no initial size or metrics are assumed.

use crate::cascade::animation_override::css_animation_may_override;
use crate::cascade::element_tree::ElementRecord;
use crate::cascade::evidence::Decision;
use crate::cascade::inherit::user_agent::user_agent_inherited_uncertainty;
use crate::cascade::inline::{Sheets, inline_wins};
use crate::cascade::longhand::decide_longhand;
use crate::cascade::rule_lookup::inferred_candidate_rule_ids;
use crate::cascade::unknown_sheets::applicable_unknown_sheets;
use dui_core::source_model as sm;
use sm::StyleProperty::FontSize;

fn absolute(value: &sm::StyleValue) -> Option<f64> {
    let sm::StyleValue::Length { value, unit } = value else {
        return None;
    };
    let px = if *unit == sm::LengthUnit::Px {
        *value
    } else if *unit == sm::LengthUnit::Pt {
        value * 96.0 / 72.0
    } else {
        return None;
    };
    (px.is_finite() && px >= 0.0).then_some(px)
}

/// A single unconditional inline model declaration can compete with the
/// stylesheet. An open style, a conditional value or an unknown size cannot.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub(in crate::cascade) struct InlineSize {
    px: f64,
    important: bool,
}

impl InlineSize {
    pub(in crate::cascade) fn read(element: &sm::Element) -> Option<Self> {
        let mut sizes = element
            .style
            .iter()
            .filter(|d| d.property == FontSize && d.from.syntax == sm::StyleSyntax::Inline);
        let size = sizes.next()?;
        if sizes.next().is_some() || size.when.is_some() || !element.prop_sources.is_empty() {
            return None;
        }
        Some(Self {
            px: absolute(&size.value)?,
            important: size.important?,
        })
    }
}

/// A descendant's decision can depend on an ancestor's inline size even when
/// both branches match precisely the same selectors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cascade) enum SizeInput {
    Unknown,
    Sheet { may_inherit: bool },
    Inline { px_bits: u64, important: bool },
}

impl ElementRecord {
    pub(in crate::cascade) fn size_input(&self) -> SizeInput {
        if self.attrs_open {
            SizeInput::Unknown
        } else if let Some(size) = self.inline_font_size {
            SizeInput::Inline {
                px_bits: size.px.to_bits(),
                important: size.important,
            }
        } else if self.inline_possible.font_size {
            SizeInput::Unknown
        } else {
            SizeInput::Sheet {
                may_inherit: !user_agent_inherited_uncertainty(&self.tag, FontSize),
            }
        }
    }
}

/// Resolve the declaring element's own absolute size, following inherited
/// font-size only as far as an actual winner. No default is a proof.
pub(super) fn specified_px(sheets: Sheets<'_>) -> Option<f64> {
    let mut ctx = sheets.ctx;
    if !applicable_unknown_sheets(ctx.table, ctx.viewport, ctx.color_scheme).is_empty() {
        return None;
    }
    let ids = inferred_candidate_rule_ids(ctx.table, ctx.tree.table_identity, "font-size");
    loop {
        let element = ctx.tree.element(ctx.element);
        let input = element.size_input();
        if input == SizeInput::Unknown
            || css_animation_may_override(ctx, sheets.settled_execution, "font-size")
        {
            return None;
        }
        let winner = decide_longhand(ctx, &ids, FontSize, "font-size");
        if let Some(size) = element.inline_font_size
            && inline_wins(ctx, &winner, &ids, "font-size", size.important)
        {
            return Some(size.px);
        }
        match winner {
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } if value == "inherit" => {}
            Decision::Winner { value, .. } => {
                // Like inherited lengths, em uses the specified size before font minimums.
                return absolute(&value);
            }
            Decision::Absent if matches!(input, SizeInput::Sheet { may_inherit: true }) => {}
            Decision::Absent | Decision::Unresolved { .. } => return None,
        }
        ctx = ctx.at(element.parent?);
    }
}
