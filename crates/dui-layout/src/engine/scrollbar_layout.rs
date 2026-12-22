//! The space that scrollbars and their gutters take in a box.

use super::{
    output::EdgeSizes, reasons::push_scrollbar_reason, scrollbar_placement, style_values::keyword,
    writing_mode::WritingModeOrientation,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use taffy::{Overflow, prelude::Style};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ScrollbarPresence {
    Absent,
    Present,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ScrollbarWidthValue {
    Auto,
    Thin,
    None,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ScrollbarGutterValue {
    Auto,
    Stable,
    StableBothEdges,
    Unknown,
}

/// One element's classic-scrollbar reservation plan. `vertical` is the vertical scroll
/// indicator at an inline edge; `horizontal` is the horizontal indicator at the block
/// end. Taffy represents each gutter with one scalar thickness, so `stable both-edges`
/// uses a doubled scalar only when no horizontal gutter needs the single thickness, and
/// the resulting one-sided content-frame offset is corrected in the final box tree.
#[derive(Clone, Debug)]
pub(super) struct ScrollbarLayoutPlan {
    taffy_thickness: f64,
    pub(super) edges: EdgeSizes,
    pub(super) content_shift: (f64, f64),
    vertical: ScrollbarPresence,
    horizontal: ScrollbarPresence,
    overflow_axes: Option<[String; 2]>,
    force_vertical_scroll: bool,
    pub(super) inline_unknown: bool,
    pub(super) block_unknown: bool,
    pub(super) inline_reasons: Vec<String>,
    pub(super) block_reasons: Vec<String>,
}

fn scrollbar_width_value(style: &ComputedStyle) -> ScrollbarWidthValue {
    if style
        .unresolved_values
        .contains_key(&sm::StyleProperty::ScrollbarWidth)
    {
        return ScrollbarWidthValue::Unknown;
    }
    match keyword(&style.values, sm::StyleProperty::ScrollbarWidth).unwrap_or("auto") {
        "auto" | "initial" | "unset" => ScrollbarWidthValue::Auto,
        "thin" => ScrollbarWidthValue::Thin,
        "none" => ScrollbarWidthValue::None,
        _ => ScrollbarWidthValue::Unknown,
    }
}

fn scrollbar_gutter_value(style: &ComputedStyle) -> ScrollbarGutterValue {
    if style
        .unresolved_values
        .contains_key(&sm::StyleProperty::ScrollbarGutter)
    {
        return ScrollbarGutterValue::Unknown;
    }
    match keyword(&style.values, sm::StyleProperty::ScrollbarGutter).unwrap_or("auto") {
        "auto" | "initial" | "unset" => ScrollbarGutterValue::Auto,
        "stable" => ScrollbarGutterValue::Stable,
        "stable both-edges" => ScrollbarGutterValue::StableBothEdges,
        _ => ScrollbarGutterValue::Unknown,
    }
}

fn overflow_input_keyword(value: Option<&str>) -> Option<String> {
    match value.unwrap_or("visible") {
        "visible" | "initial" | "unset" => Some("visible".to_owned()),
        "hidden" => Some("hidden".to_owned()),
        "clip" => Some("clip".to_owned()),
        "scroll" => Some("scroll".to_owned()),
        "auto" | "overlay" => Some("auto".to_owned()),
        _ => None,
    }
}

/// CSS Overflow 3 §3.1 pair conversion: when one axis neither clips nor stays visible,
/// `visible` computes to `auto` and `clip` computes to `hidden` on the other axis.
fn computed_overflow_axes(style: &ComputedStyle) -> Option<[String; 2]> {
    if style
        .unresolved_values
        .contains_key(&sm::StyleProperty::OverflowX)
        || style
            .unresolved_values
            .contains_key(&sm::StyleProperty::OverflowY)
    {
        return None;
    }
    let axes = [
        overflow_input_keyword(keyword(&style.values, sm::StyleProperty::OverflowX))?,
        overflow_input_keyword(keyword(&style.values, sm::StyleProperty::OverflowY))?,
    ];
    let mut computed = axes.clone();
    for axis in 0..2 {
        let other = 1 - axis;
        if !matches!(axes[other].as_str(), "visible" | "clip") {
            if axes[axis] == "visible" {
                computed[axis] = "auto".to_owned();
            } else if axes[axis] == "clip" {
                computed[axis] = "hidden".to_owned();
            }
        }
    }
    Some(computed)
}

fn taffy_overflow(value: &str) -> Overflow {
    match value {
        "hidden" => Overflow::Hidden,
        "scroll" | "auto" => Overflow::Scroll,
        "clip" => Overflow::Clip,
        _ => Overflow::Visible,
    }
}

/// Compute the reserved classic-scrollbar space from specification inputs. No value is
/// guessed: overlay and `scrollbar-width:none` prove zero, a proven classic thickness
/// proves the nonzero reservation, and every other potentially space-consuming case
/// carries an axis-specific unknown. `overflow:auto` remains unknown when its presence
/// depends on content overflow; this engine does not treat the no-scrollbar first pass
/// as proof of the final overflow state.
pub(super) fn scrollbar_layout_plan(
    style: &ComputedStyle,
    environment: Option<sm::ScrollbarEnvironment>,
    orientation: WritingModeOrientation,
) -> ScrollbarLayoutPlan {
    let width = scrollbar_width_value(style);
    let gutter = scrollbar_gutter_value(style);
    let overflow_axes = computed_overflow_axes(style);
    let stable = matches!(
        gutter,
        ScrollbarGutterValue::Stable | ScrollbarGutterValue::StableBothEdges
    );
    let mut vertical = ScrollbarPresence::Unknown;
    let mut horizontal = ScrollbarPresence::Unknown;
    if width == ScrollbarWidthValue::None {
        vertical = ScrollbarPresence::Absent;
        horizontal = ScrollbarPresence::Absent;
    } else if let Some([inline, block]) = overflow_axes.as_ref() {
        vertical = match block.as_str() {
            "scroll" => ScrollbarPresence::Present,
            "auto" if stable => ScrollbarPresence::Present,
            "auto" => ScrollbarPresence::Unknown,
            "hidden" if stable => ScrollbarPresence::Present,
            "hidden" if gutter == ScrollbarGutterValue::Unknown => ScrollbarPresence::Unknown,
            "hidden" => ScrollbarPresence::Absent,
            _ => ScrollbarPresence::Absent,
        };
        horizontal = match inline.as_str() {
            "scroll" => ScrollbarPresence::Present,
            "auto" => ScrollbarPresence::Unknown,
            _ => ScrollbarPresence::Absent,
        };
        if width == ScrollbarWidthValue::Unknown {
            if vertical != ScrollbarPresence::Absent {
                vertical = ScrollbarPresence::Unknown;
            }
            if horizontal != ScrollbarPresence::Absent {
                horizontal = ScrollbarPresence::Unknown;
            }
        }
    }

    let mut inline_reasons = Vec::new();
    let mut block_reasons = Vec::new();
    let mut inline_unknown = false;
    let mut block_unknown = false;
    let vertical_potential = vertical != ScrollbarPresence::Absent;
    let horizontal_potential = horizontal != ScrollbarPresence::Absent;
    // A vertical (inline-edge) scroll indicator consumes inline content-box space, a
    // horizontal one consumes block space. Each reason is attributed to the axis whose
    // content box it can change; the outer border box never depends on it.
    fn thickness_reason(
        inline: &mut Vec<String>,
        block: &mut Vec<String>,
        reason: &str,
        vertical_potential: bool,
        horizontal_potential: bool,
    ) {
        if vertical_potential {
            push_scrollbar_reason(inline, reason);
        }
        if horizontal_potential {
            push_scrollbar_reason(block, reason);
        }
    }
    let mut thickness = 0.0;
    let mut thickness_unknown = false;
    let mut zero_proven =
        width == ScrollbarWidthValue::None || (!vertical_potential && !horizontal_potential);
    if width == ScrollbarWidthValue::Unknown && (vertical_potential || horizontal_potential) {
        thickness_unknown = true;
        thickness_reason(
            &mut inline_reasons,
            &mut block_reasons,
            "scrollbarWidth: used width keyword is not proven",
            vertical_potential,
            horizontal_potential,
        );
    } else if vertical_potential || horizontal_potential {
        match environment {
            Some(sm::ScrollbarEnvironment {
                kind: sm::ScrollbarType::Overlay,
                ..
            }) => {
                zero_proven = true;
            }
            Some(sm::ScrollbarEnvironment {
                kind: sm::ScrollbarType::Classic,
                auto_thickness,
                thin_thickness,
            }) => {
                let proven = match width {
                    ScrollbarWidthValue::Auto => auto_thickness,
                    ScrollbarWidthValue::Thin => thin_thickness,
                    _ => None,
                };
                if let Some(value) = proven.filter(|value| value.is_finite() && *value > 0.0) {
                    thickness = value;
                } else {
                    thickness_unknown = true;
                    let value_name = match width {
                        ScrollbarWidthValue::Thin => "thin",
                        _ => "auto",
                    };
                    thickness_reason(
                        &mut inline_reasons,
                        &mut block_reasons,
                        &format!(
                            "scrollbarWidth: classic {value_name} scrollbar thickness is not proven by the environment"
                        ),
                        vertical_potential,
                        horizontal_potential,
                    );
                }
            }
            None => {
                thickness_unknown = true;
                thickness_reason(
                    &mut inline_reasons,
                    &mut block_reasons,
                    "scrollbarWidth: scrollbar type is not proven by the environment",
                    vertical_potential,
                    horizontal_potential,
                );
            }
        }
    }

    if thickness_unknown {
        inline_unknown |= vertical_potential;
        block_unknown |= horizontal_potential;
    }
    if !zero_proven {
        if vertical == ScrollbarPresence::Unknown {
            inline_unknown = true;
            push_scrollbar_reason(
                &mut inline_reasons,
                "scrollbarWidth: vertical scrollbar presence depends on unproven content overflow or an unproven gutter value",
            );
        }
        if horizontal == ScrollbarPresence::Unknown {
            block_unknown = true;
            push_scrollbar_reason(
                &mut block_reasons,
                "scrollbarWidth: horizontal scrollbar presence depends on unproven content overflow",
            );
        }
        if orientation != WritingModeOrientation::Horizontal
            && (vertical_potential || horizontal_potential)
        {
            inline_unknown = true;
            block_unknown = true;
            thickness_reason(
                &mut inline_reasons,
                &mut block_reasons,
                "scrollbarWidth: scrollbar edges in non-horizontal writing mode are not proven",
                vertical_potential,
                horizontal_potential,
            );
        }
    }

    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    let mut edges = EdgeSizes::default();
    let mut content_shift = (0.0, 0.0);
    let sides = scrollbar_placement::Sides::of(&style.values, rtl);
    // Overflow-dependent presence starts from the specification's no-scrollbar first
    // pass. Only a proven-present gutter reserves solver space; an unknown presence is
    // reported through `unresolved` rather than guessed as either present or absent.
    let mut taffy_thickness =
        if vertical == ScrollbarPresence::Present || horizontal == ScrollbarPresence::Present {
            thickness
        } else {
            0.0
        };
    let both_edges = gutter == ScrollbarGutterValue::StableBothEdges
        && vertical == ScrollbarPresence::Present
        && thickness > 0.0
        && !thickness_unknown
        && orientation == WritingModeOrientation::Horizontal;
    if both_edges {
        if horizontal == ScrollbarPresence::Absent {
            taffy_thickness = thickness * 2.0;
            edges.left = thickness;
            edges.right = thickness;
            content_shift = (if rtl { -thickness } else { thickness }, 0.0);
        } else {
            inline_unknown = true;
            push_scrollbar_reason(
                &mut inline_reasons,
                "scrollbarGutter: stable both-edges with horizontal scrollbar space is not representable in the layout solver",
            );
            if rtl {
                edges.left = thickness;
            } else {
                edges.right = thickness;
            }
        }
    } else if thickness > 0.0 && vertical == ScrollbarPresence::Present {
        if sides.vertical_left {
            edges.left = thickness;
        } else {
            edges.right = thickness;
        }
    }
    if thickness > 0.0 && horizontal == ScrollbarPresence::Present {
        if sides.horizontal_top {
            edges.top = thickness;
        } else {
            edges.bottom = thickness;
        }
    }
    if !both_edges {
        content_shift = sides.content_shift(
            rtl,
            edges.left.max(edges.right),
            edges.top.max(edges.bottom),
        );
    }

    let force_vertical_scroll = thickness > 0.0
        && vertical == ScrollbarPresence::Present
        && overflow_axes
            .as_ref()
            .is_some_and(|axes| axes[1] == "hidden");

    ScrollbarLayoutPlan {
        taffy_thickness,
        edges,
        content_shift,
        vertical,
        horizontal,
        overflow_axes,
        force_vertical_scroll,
        inline_unknown,
        block_unknown,
        inline_reasons,
        block_reasons,
    }
}

pub(super) fn apply_scrollbar_layout(plan: &ScrollbarLayoutPlan, out: &mut Style) {
    out.scrollbar_width = plan.taffy_thickness as f32;
    if let Some([inline, block]) = &plan.overflow_axes {
        // Taffy reserves the scalar on every axis mapped to Scroll. CSS `auto` only
        // sometimes has a scrollbar; while that presence is unproven, clip the axis like
        // hidden in the solver instead of letting the other axis's proven gutter force a
        // guessed gutter here. Measurements remain blocked by the unresolved evidence.
        let inline = if plan.horizontal == ScrollbarPresence::Unknown && inline == "auto" {
            "hidden"
        } else {
            inline.as_str()
        };
        let block = if plan.vertical == ScrollbarPresence::Unknown && block == "auto" {
            "hidden"
        } else {
            block.as_str()
        };
        out.overflow.x = taffy_overflow(inline);
        out.overflow.y = if plan.force_vertical_scroll {
            Overflow::Scroll
        } else {
            taffy_overflow(block)
        };
    }
}
