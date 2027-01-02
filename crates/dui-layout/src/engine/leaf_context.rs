//! What the solver needs to measure a box without children.

use super::{
    atomic_baseline::Replaced,
    float_shape,
    inline::{items::InlineToken, line_box::InlineStrut},
};
use crate::{
    measure::TextStyle,
    style::{LayoutEnvironment, length_expression_px},
};
use dui_core::source_model as sm;
use taffy::prelude::Size;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct FloatRect {
    pub(super) id: String,
    pub(super) top: f64,
    pub(super) bottom: f64,
    pub(super) left: f64,
    pub(super) right: f64,
    pub(super) left_float: bool,
    /// The CSS Shapes 1 float area relative to the margin box (`left`, `top`), when the
    /// float has a wrap shape; the margin box otherwise.
    pub(super) shape: Option<std::sync::Arc<float_shape::FloatShape>>,
}

#[derive(Clone, Debug)]
pub(super) struct TextIndent {
    pub(super) value: sm::StyleValue,
    pub(super) env: LayoutEnvironment,
    pub(super) font_size: f64,
}

impl TextIndent {
    fn length_px(
        length: &sm::Length,
        env: LayoutEnvironment,
        font_size: f64,
        base: f64,
        intrinsic: bool,
    ) -> Option<f64> {
        if intrinsic && length.unit == sm::LengthUnit::Percent {
            return Some(0.0);
        }
        crate::style::length_px(length, env, font_size, base)
    }

    fn value_px(
        value: &sm::StyleValue,
        env: LayoutEnvironment,
        font_size: f64,
        base: f64,
        intrinsic: bool,
        depth: usize,
    ) -> Option<f64> {
        if depth > 8 {
            return None;
        }
        match value {
            sm::StyleValue::Length { value, unit } => Self::length_px(
                &sm::Length {
                    value: *value,
                    unit: *unit,
                },
                env,
                font_size,
                base,
                intrinsic,
            ),
            sm::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => Some(sm::calculation::between(
                Self::length_px(min, env, font_size, base, intrinsic)?,
                Self::length_px(preferred, env, font_size, base, intrinsic)?,
                Self::length_px(max, env, font_size, base, intrinsic)?,
            )),
            sm::StyleValue::LengthExpression { expression } => length_expression_px(
                expression,
                env,
                font_size,
                Some(if intrinsic { 0.0 } else { base }),
                None,
            ),
            sm::StyleValue::Token { resolved, .. } => resolved.as_deref().and_then(|value| {
                Self::value_px(value, env, font_size, base, intrinsic, depth + 1)
            }),
            sm::StyleValue::Unresolved { refinement, .. } => {
                refinement.as_deref().and_then(|value| {
                    Self::value_px(value, env, font_size, base, intrinsic, depth + 1)
                })
            }
            sm::StyleValue::Color { .. }
            | sm::StyleValue::Number { .. }
            | sm::StyleValue::Keyword { .. }
            | sm::StyleValue::Tracks { .. }
            | sm::StyleValue::GridAreas { .. }
            | sm::StyleValue::GridLine { .. }
            | sm::StyleValue::Transforms { .. }
            | sm::StyleValue::FillLayers { .. }
            | sm::StyleValue::Filters { .. }
            | sm::StyleValue::Image { .. }
            | sm::StyleValue::ClipShape { .. }
            | sm::StyleValue::ScrollbarColor { .. }
            | sm::StyleValue::FontFeatures { .. }
            | sm::StyleValue::FontVariationAxes { .. }
            | sm::StyleValue::DashPattern { .. }
            | sm::StyleValue::NineSlice { .. }
            | sm::StyleValue::ImageSlice { .. }
            | sm::StyleValue::Reflection { .. }
            | sm::StyleValue::TextShadows { .. }
            | sm::StyleValue::BorderSpacing { .. }
            | sm::StyleValue::Position { .. } => None,
        }
    }

    pub(super) fn nonzero_value(value: &sm::StyleValue, depth: usize) -> bool {
        if depth > 8 {
            return true;
        }
        match value {
            sm::StyleValue::Length { value, .. } => *value != 0.0,
            sm::StyleValue::Clamp {
                min,
                preferred,
                max,
            } => min.value != 0.0 || preferred.value != 0.0 || max.value != 0.0,
            sm::StyleValue::LengthExpression { .. } => true,
            sm::StyleValue::Token { resolved, .. } => resolved
                .as_deref()
                .is_some_and(|value| Self::nonzero_value(value, depth + 1)),
            sm::StyleValue::Unresolved { refinement, .. } => refinement
                .as_deref()
                .is_none_or(|value| Self::nonzero_value(value, depth + 1)),
            sm::StyleValue::Color { .. }
            | sm::StyleValue::Number { .. }
            | sm::StyleValue::Keyword { .. }
            | sm::StyleValue::Tracks { .. }
            | sm::StyleValue::GridAreas { .. }
            | sm::StyleValue::GridLine { .. }
            | sm::StyleValue::Transforms { .. }
            | sm::StyleValue::FillLayers { .. }
            | sm::StyleValue::Filters { .. }
            | sm::StyleValue::Image { .. }
            | sm::StyleValue::ClipShape { .. }
            | sm::StyleValue::ScrollbarColor { .. }
            | sm::StyleValue::FontFeatures { .. }
            | sm::StyleValue::FontVariationAxes { .. }
            | sm::StyleValue::DashPattern { .. }
            | sm::StyleValue::NineSlice { .. }
            | sm::StyleValue::ImageSlice { .. }
            | sm::StyleValue::Reflection { .. }
            | sm::StyleValue::TextShadows { .. }
            | sm::StyleValue::BorderSpacing { .. }
            | sm::StyleValue::Position { .. } => false,
        }
    }

    pub(super) fn nonzero(&self) -> bool {
        Self::nonzero_value(&self.value, 0)
    }

    /// Used indent for one layout pass. CSS Text 3 §8.1 resolves percentages against
    /// the block container's own inline-axis inner size and treats them as zero while
    /// that size is being determined intrinsically.
    pub(super) fn px(&self, inner_width: Option<f64>, intrinsic: bool) -> Option<f64> {
        let base = inner_width.unwrap_or(0.0);
        Self::value_px(&self.value, self.env, self.font_size, base, intrinsic, 0)
            .filter(|px| px.is_finite())
    }
}

/// Natural content-box dimensions of a replaced leaf, one axis at a time.
/// A missing axis is unknown evidence, not a zero size: measure-time fallbacks
/// stay in the measure path and the unresolved reason stays on the box.
#[derive(Clone, Copy, Debug)]
pub(super) struct IntrinsicSize {
    pub(super) width: Option<f64>,
    pub(super) height: Option<f64>,
    /// The two sides only say the ratio: a drawing with a view box and no size of its own is
    /// as wide as the room it has (CSS 2.2 §10.3.2).
    pub(super) only_ratio: bool,
    /// Whether one side follows from the other. A picture has such a ratio; a control and an
    /// embedded document have two sides that say nothing about each other.
    pub(super) proportional: bool,
}

impl IntrinsicSize {
    pub(super) fn full(width: f64, height: f64) -> Self {
        Self {
            width: Some(width),
            height: Some(height),
            only_ratio: false,
            proportional: true,
        }
    }

    /// The two sides of a picture, whose ratio it keeps.
    pub(super) fn pair(self) -> Option<(f64, f64)> {
        self.width.zip(self.height).filter(|_| self.proportional)
    }
}

#[derive(Clone, Debug)]
pub(super) struct LeafContext {
    pub(super) text: String,
    pub(super) style: TextStyle,
    pub(super) container_normal_line_height: Option<f64>,
    pub(super) container_strut: InlineStrut,
    pub(super) intrinsic: Option<IntrinsicSize>,
    pub(super) float_rects: Vec<FloatRect>,
    /// The width of the floats that are on the line when nothing limits it.
    pub(super) floats_on_line: f64,
    pub(super) replaced_shrink_to_available: bool,
    pub(super) no_wrap: bool,
    /// Wrapped text is as wide as its longest line (Flutter `TextWidthBasis.longestLine`).
    pub(super) longest_line: bool,
    /// The last line that is shown holds as much of the text after it as fits, before an
    /// ellipsis (`truncationPosition`).
    pub(super) fills_last_line: bool,
    /// What the width of the text is rounded up to, beyond the unit of the layout
    /// (`textWidthRounding`).
    pub(super) width_unit: Option<f64>,
    /// The text takes a whole number of points down (`pixelSnapping: text-point`).
    pub(super) whole_height: bool,
    pub(super) measure_insets: Size<f64>,
    pub(super) inline_tokens: Vec<InlineToken>,
    pub(super) text_indent: Option<TextIndent>,
    /// No in-flow line box. Only the fixed insets contribute to intrinsic size.
    pub(super) no_content: bool,
    /// Line clamp of a line-clamp container: content after this many line boxes does
    /// not count toward the automatic block size (CSS Overflow 4 §line-clamp-containers).
    pub(super) max_lines: Option<usize>,
    /// The box keeps room for this many lines of its own text.
    pub(super) min_lines: u32,
    /// Size containment: the contents count as this content-box size on each contained axis.
    pub(super) contained_size: Option<Size<Option<f64>>>,
    /// The baseline of the first line from the top of the box, once
    /// [`leaf_baselines`](super::leaf_baselines) has read it.
    pub(super) first_baseline: Option<f32>,
    /// Where the text of a form control stands in it.
    pub(super) control_baseline: Option<Replaced>,
}
