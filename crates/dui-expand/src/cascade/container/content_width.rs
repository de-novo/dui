//! The proven content width of a container.

use super::establishment::{
    display_has_inner_type, display_preserves_fixed_width_child, query_length_px,
};
use super::layout_evidence::{
    container_compile_animation_uncertain, container_scrollbar_may_consume_inline_space,
    container_unmodeled_animation_layout_uncertain, container_unmodeled_layout_uncertain,
};
use super::size::{container_horizontal_side_decision, container_side_decision};
use crate::cascade::animation_override::css_animation_may_override;
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::evidence::Decision;
use dui_core::source_model as sm;

/// Prove the content-box inline size of a query container whose writing mode is horizontal.
/// Returns `None` whenever any participating fact is unproven. Width may clamp through
/// min/max-width, padding and border subtract under border-box sizing, and flex/grid item
/// shrink makes a fixed width only a maximum rather than the final size.
pub(super) fn proven_container_content_width(
    ctx: ElementCascadeCtx<'_>,
    root_font_size: Option<f64>,
) -> Option<f64> {
    let record = ctx.tree.element(ctx.element);
    if record.inline_possible.style
        || record.attrs_open
        || container_compile_animation_uncertain(ctx)
        || container_unmodeled_animation_layout_uncertain(ctx)
        || container_unmodeled_layout_uncertain(ctx)
    {
        return None;
    }
    let container = ContainerWidth {
        ctx,
        root_font_size,
    };
    let Declared::Px(mut width) = container.declared("width")? else {
        return None;
    };
    if container_scrollbar_may_consume_inline_space(ctx) || !keeps_fixed_width(ctx) {
        return None;
    }
    let minimum = container.declared("min-width")?;
    let maximum = container.declared("max-width")?;
    match maximum {
        Declared::Px(maximum) => width = width.min(maximum),
        Declared::Absent => {}
        Declared::Keyword(keyword) if keyword == "none" => {}
        Declared::Keyword(_) => return None,
    }
    match minimum {
        Declared::Px(minimum) => width = width.max(minimum),
        Declared::Absent => {}
        Declared::Keyword(_) => return None,
    }
    let border_box = match container.declared("box-sizing")? {
        Declared::Keyword(keyword) if keyword == "border-box" => true,
        Declared::Keyword(keyword) if keyword == "content-box" => false,
        Declared::Absent => false,
        Declared::Keyword(_) | Declared::Px(_) => return None,
    };
    if border_box {
        for side in ["left", "right"] {
            width -= container.padding(side)?;
        }
        for side in ["left", "right"] {
            width -= container.border(side)?;
        }
    }
    Some(width.max(0.0))
}

/// What the cascade proves about one property of the container.
enum Declared {
    Absent,
    Px(f64),
    Keyword(String),
}

struct ContainerWidth<'a> {
    ctx: ElementCascadeCtx<'a>,
    root_font_size: Option<f64>,
}

impl ContainerWidth<'_> {
    /// `None` when the declaration, or the size its length has, is unproven.
    fn declared(&self, property: &str) -> Option<Declared> {
        match container_horizontal_side_decision(self.ctx, property) {
            Decision::Absent => Some(Declared::Absent),
            Decision::Winner {
                value: sm::StyleValue::Length { value, unit },
                ..
            } => query_length_px(
                &sm::Length { value, unit },
                self.root_font_size,
                self.ctx.tree.length_viewport(self.ctx.viewport),
            )
            .map(Declared::Px),
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } => Some(Declared::Keyword(value)),
            Decision::Winner { .. } | Decision::Unresolved { .. } => None,
        }
    }

    fn padding(&self, side: &str) -> Option<f64> {
        match self.declared(&format!("padding-{side}"))? {
            Declared::Px(px) => Some(px),
            Declared::Absent => Some(0.0),
            Declared::Keyword(_) => None,
        }
    }

    /// Border widths collapse to zero when the matching style is none or hidden.
    fn border(&self, side: &str) -> Option<f64> {
        let Declared::Keyword(style) = self.declared_style(&format!("border-{side}-style"))? else {
            return Some(0.0);
        };
        match style.as_str() {
            "none" | "hidden" => Some(0.0),
            "dotted" | "dashed" | "solid" | "double" | "groove" | "ridge" | "inset" | "outset" => {
                match self.declared(&format!("border-{side}-width"))? {
                    Declared::Absent => Some(3.0),
                    Declared::Px(px) => Some(px),
                    Declared::Keyword(value) => dui_css::value::border_width_keyword_px(&value),
                }
            }
            _ => None,
        }
    }

    fn declared_style(&self, property: &str) -> Option<Declared> {
        match self.declared(property)? {
            Declared::Px(_) => None,
            style => Some(style),
        }
    }
}

/// Whether it is proven that nothing around the box squeezes it, so that a fixed width is its final inline
/// size.
///
/// `display: contents` ancestors do not generate a protecting box, so the first generated
/// ancestor decides whether the container is a flex/grid item; every ancestor still has to
/// be checked for a proven non-`none` display.
fn keeps_fixed_width(ctx: ElementCascadeCtx<'_>) -> bool {
    let mut formatting_display = None;
    for index in ctx.tree.ancestors(ctx.element) {
        let record = ctx.tree.element(index);
        if record.inline_possible.style
            || record.attrs_open
            || css_animation_may_override(ctx.at(index), false, "display")
        {
            return false;
        }
        match container_side_decision(ctx.at(index), "display") {
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } => {
                let value = value.to_ascii_lowercase();
                if value == "none" {
                    return false;
                }
                if formatting_display.is_none() && value != "contents" {
                    formatting_display = Some(value);
                }
            }
            // The initial display is inline. An inline context does not squeeze a block
            // child with a definite width, but ancestors above it still need the `none`
            // scan.
            Decision::Absent => {}
            _ => return false,
        }
    }
    let Some(display) = formatting_display else {
        return true;
    };
    let flex = display_has_inner_type(&display, "flex");
    if flex || display_has_inner_type(&display, "grid") {
        keeps_width_as_item(ctx, flex)
    } else {
        display_preserves_fixed_width_child(&display)
    }
}

/// Whether a flex or grid item with a fixed width neither shrinks nor grows.
fn keeps_width_as_item(ctx: ElementCascadeCtx<'_>, flex: bool) -> bool {
    let decided = |property| container_horizontal_side_decision(ctx, property);
    let is_zero = |value: &sm::StyleValue| match value {
        sm::StyleValue::Number { value } => *value == 0.0,
        sm::StyleValue::Keyword { value } => value == "0",
        _ => false,
    };
    let is_auto = |value: &sm::StyleValue| matches!(value, sm::StyleValue::Keyword { value } if value == "auto");
    if !matches!(
        decided("min-width").value(),
        Some(sm::StyleValue::Length { .. })
    ) || !decided("flex-shrink").value().is_some_and(is_zero)
    {
        return false;
    }
    // Positive growth can enlarge the preferred size, while a non-auto
    // basis replaces it as the item's preferred main-axis size (Flexbox
    // §7.2.3). Direction and writing-mode proof live in the layout bridge,
    // so the compile-time subset stays conservative here.
    let unset_or = |property, is_initial: &dyn Fn(&sm::StyleValue) -> bool| match decided(property)
    {
        Decision::Absent => true,
        Decision::Winner { value, .. } => is_initial(&value),
        Decision::Unresolved { .. } => false,
    };
    !flex || unset_or("flex-grow", &is_zero) && unset_or("flex-basis", &is_auto)
}
