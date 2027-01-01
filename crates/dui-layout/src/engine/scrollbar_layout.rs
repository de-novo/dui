//! The space that scrollbars and their gutters take in a box.

use super::{
    output::EdgeSizes, reasons::push_scrollbar_reason, scrollbar_placement, style_values::keyword,
    writing_mode::WritingModeOrientation,
};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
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
    /// Only whether the contents overflow decides if there is a vertical scrollbar.
    pub(super) vertical_by_overflow: bool,
    pub(super) inline_unknown: bool,
    pub(super) block_unknown: bool,
    pub(super) inline_reasons: Vec<String>,
    pub(super) block_reasons: Vec<String>,
}

impl ScrollbarWidthValue {
    /// The keyword, where it is proven.
    fn keyword(self) -> Option<&'static str> {
        match self {
            Self::Auto => Some("auto"),
            Self::Thin => Some("thin"),
            Self::None => Some("none"),
            Self::Unknown => None,
        }
    }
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

/// The thickness a style gives its scrollbars itself, in pixels (`scrollbarThickness`).
pub(super) fn own_thickness(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    let value = values.get(&sm::StyleProperty::ScrollbarThickness)?;
    value_length_px(value, env, font_size, 0.0).filter(|thickness| *thickness >= 0.0)
}

/// What a style says about the thickness of its scrollbars.
#[derive(Clone, Copy)]
struct AskedThickness {
    width: ScrollbarWidthValue,
    own: Option<f64>,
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

/// Which scroll indicators a box has.
#[derive(Clone, Copy)]
struct Indicators {
    vertical: ScrollbarPresence,
    horizontal: ScrollbarPresence,
}

impl Indicators {
    fn of(
        width: ScrollbarWidthValue,
        gutter: ScrollbarGutterValue,
        overflow_axes: Option<&[String; 2]>,
    ) -> Self {
        use ScrollbarPresence::{Absent, Present, Unknown};
        if width == ScrollbarWidthValue::None {
            return Self {
                vertical: Absent,
                horizontal: Absent,
            };
        }
        let Some([inline, block]) = overflow_axes else {
            return Self {
                vertical: Unknown,
                horizontal: Unknown,
            };
        };
        let stable = matches!(
            gutter,
            ScrollbarGutterValue::Stable | ScrollbarGutterValue::StableBothEdges
        );
        let vertical = match block.as_str() {
            "scroll" => Present,
            "auto" | "hidden" if stable => Present,
            "auto" => Unknown,
            "hidden" if gutter == ScrollbarGutterValue::Unknown => Unknown,
            _ => Absent,
        };
        let horizontal = match inline.as_str() {
            "scroll" => Present,
            "auto" => Unknown,
            _ => Absent,
        };
        // An unproven width keyword may be `none`, which removes both.
        let proven = |presence| match presence {
            Present if width == ScrollbarWidthValue::Unknown => Unknown,
            presence => presence,
        };
        Self {
            vertical: proven(vertical),
            horizontal: proven(horizontal),
        }
    }

    fn vertical_potential(self) -> bool {
        self.vertical != ScrollbarPresence::Absent
    }

    fn horizontal_potential(self) -> bool {
        self.horizontal != ScrollbarPresence::Absent
    }

    fn potential(self) -> bool {
        self.vertical_potential() || self.horizontal_potential()
    }
}

/// What is not proven about the space of each axis.
///
/// A vertical (inline-edge) scroll indicator consumes inline content-box space, a
/// horizontal one consumes block space. Each reason is attributed to the axis whose
/// content box it can change; the outer border box never depends on it.
#[derive(Default)]
struct Unproven {
    inline: bool,
    block: bool,
    inline_reasons: Vec<String>,
    block_reasons: Vec<String>,
}

impl Unproven {
    fn inline(&mut self, reason: &str) {
        self.inline = true;
        push_scrollbar_reason(&mut self.inline_reasons, reason);
    }

    fn block(&mut self, reason: &str) {
        self.block = true;
        push_scrollbar_reason(&mut self.block_reasons, reason);
    }

    /// Adds the reason to each axis that an indicator can take space from.
    fn potential(&mut self, indicators: Indicators, reason: &str) {
        if indicators.vertical_potential() {
            self.inline(reason);
        }
        if indicators.horizontal_potential() {
            self.block(reason);
        }
    }

    fn presence(&mut self, indicators: Indicators, orientation: WritingModeOrientation) {
        if indicators.vertical == ScrollbarPresence::Unknown {
            self.inline(
                "scrollbarWidth: vertical scrollbar presence depends on unproven content overflow or an unproven gutter value",
            );
        }
        if indicators.horizontal == ScrollbarPresence::Unknown {
            self.block(
                "scrollbarWidth: horizontal scrollbar presence depends on unproven content overflow",
            );
        }
        if orientation != WritingModeOrientation::Horizontal && indicators.potential() {
            self.inline = true;
            self.block = true;
            self.potential(
                indicators,
                "scrollbarWidth: scrollbar edges in non-horizontal writing mode are not proven",
            );
        }
    }
}

/// How thick the scrollbars of a box are.
enum Thickness {
    Proven(f64),
    /// No scrollbar takes space.
    Zero,
    Unknown,
}

impl Thickness {
    /// The thickness, or why it is not proven.
    fn of(
        AskedThickness { width, own }: AskedThickness,
        environment: Option<sm::ScrollbarEnvironment>,
        indicators: Indicators,
        unproven: &mut Unproven,
    ) -> Self {
        if !indicators.potential() {
            return Self::Zero;
        }
        match sm::scrollbar_space(environment, width.keyword(), own) {
            Ok(0.0) => Self::Zero,
            Ok(space) => Self::Proven(space),
            Err(reason) => {
                unproven.potential(indicators, reason);
                Self::Unknown
            }
        }
    }

    fn px(&self) -> f64 {
        match self {
            Self::Proven(value) => *value,
            Self::Zero | Self::Unknown => 0.0,
        }
    }
}

/// The space that proven scrollbars take.
struct Reserved {
    taffy_thickness: f64,
    edges: EdgeSizes,
    content_shift: (f64, f64),
}

/// Overflow-dependent presence starts from the specification's no-scrollbar first
/// pass. Only a proven-present gutter reserves solver space; an unknown presence is
/// reported through `unresolved` rather than guessed as either present or absent.
fn reserved_space(
    style: &ComputedStyle,
    indicators: Indicators,
    thickness: f64,
    both_edges: bool,
    unproven: &mut Unproven,
) -> Reserved {
    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    let sides = scrollbar_placement::Sides::of(&style.values, rtl);
    let vertical = indicators.vertical == ScrollbarPresence::Present;
    let horizontal = indicators.horizontal == ScrollbarPresence::Present;
    let mut edges = EdgeSizes::default();
    let mut content_shift = (0.0, 0.0);
    let mut taffy_thickness = if vertical || horizontal {
        thickness
    } else {
        0.0
    };
    if both_edges {
        if indicators.horizontal == ScrollbarPresence::Absent {
            taffy_thickness = thickness * 2.0;
            edges.left = thickness;
            edges.right = thickness;
            content_shift = (if rtl { -thickness } else { thickness }, 0.0);
        } else {
            unproven.inline(
                "scrollbarGutter: stable both-edges with horizontal scrollbar space is not representable in the layout solver",
            );
            if rtl {
                edges.left = thickness;
            } else {
                edges.right = thickness;
            }
        }
    } else if vertical {
        if sides.vertical_left {
            edges.left = thickness;
        } else {
            edges.right = thickness;
        }
    }
    if horizontal {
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
    Reserved {
        taffy_thickness,
        edges,
        content_shift,
    }
}

/// The gutter that the style of a root element asks of the viewport.
pub(super) fn viewport_gutter(
    (style, env, font_size): (&ComputedStyle, LayoutEnvironment, f64),
    environment: Option<sm::ScrollbarEnvironment>,
    orientation: WritingModeOrientation,
) -> Option<sm::ViewportGutter> {
    let proven = |property| {
        (!style.unresolved_values.contains_key(&property))
            .then(|| keyword(&style.values, property).unwrap_or("auto"))
    };
    let asked = sm::AskedGutter {
        gutter: proven(sm::StyleProperty::ScrollbarGutter),
        width: proven(sm::StyleProperty::ScrollbarWidth),
        own_thickness: own_thickness(&style.values, env, font_size),
        horizontal: orientation == WritingModeOrientation::Horizontal,
    };
    sm::ViewportGutter::of(asked, environment)
}

/// Compute the reserved classic-scrollbar space from specification inputs. No value is
/// guessed: overlay and `scrollbar-width:none` prove zero, a proven classic thickness
/// proves the nonzero reservation, and every other potentially space-consuming case
/// carries an axis-specific unknown. `overflow:auto` remains unknown when its presence
/// depends on content overflow; this engine does not treat the no-scrollbar first pass
/// as proof of the final overflow state.
pub(super) fn scrollbar_layout_plan(
    (style, env, font_size): (&ComputedStyle, LayoutEnvironment, f64),
    environment: Option<sm::ScrollbarEnvironment>,
    orientation: WritingModeOrientation,
) -> ScrollbarLayoutPlan {
    let width = scrollbar_width_value(style);
    let gutter = scrollbar_gutter_value(style);
    let overflow_axes = computed_overflow_axes(style);
    let own = own_thickness(&style.values, env, font_size);
    // A horizontal inset bar with its own thickness takes its stable
    // space on the scrolling axis only. CSS gutters still reserve an
    // inline edge on overflow-y:hidden, even without a vertical thumb.
    let horizontal_only = own.is_some()
        && gutter == ScrollbarGutterValue::Stable
        && overflow_axes
            .as_ref()
            .is_some_and(|[x, y]| x == "scroll" && y == "hidden");
    let effective = if horizontal_only {
        ScrollbarGutterValue::Auto
    } else {
        gutter
    };
    let indicators = Indicators::of(width, effective, overflow_axes.as_ref());
    let mut unproven = Unproven::default();
    let asked = AskedThickness { width, own };
    let thickness = Thickness::of(asked, environment, indicators, &mut unproven);
    if !matches!(thickness, Thickness::Zero) {
        unproven.presence(indicators, orientation);
    }
    let thickness = thickness.px();
    let vertical_space = thickness > 0.0 && indicators.vertical == ScrollbarPresence::Present;
    let both_edges = gutter == ScrollbarGutterValue::StableBothEdges
        && vertical_space
        && orientation == WritingModeOrientation::Horizontal;
    let reserved = reserved_space(style, indicators, thickness, both_edges, &mut unproven);
    let force_vertical_scroll = vertical_space
        && overflow_axes
            .as_ref()
            .is_some_and(|axes| axes[1] == "hidden");
    let vertical_by_overflow = orientation == WritingModeOrientation::Horizontal
        && gutter == ScrollbarGutterValue::Auto
        && indicators.vertical == ScrollbarPresence::Unknown
        && overflow_axes.as_ref().is_some_and(|axes| axes[1] == "auto");
    ScrollbarLayoutPlan {
        taffy_thickness: reserved.taffy_thickness,
        edges: reserved.edges,
        content_shift: reserved.content_shift,
        vertical: indicators.vertical,
        horizontal: indicators.horizontal,
        overflow_axes,
        force_vertical_scroll,
        vertical_by_overflow,
        inline_unknown: unproven.inline,
        block_unknown: unproven.block,
        inline_reasons: unproven.inline_reasons,
        block_reasons: unproven.block_reasons,
    }
}

impl ScrollbarLayoutPlan {
    /// The plan of the box whose overflow is that of the viewport. There `visible` is `auto`
    /// (CSS Overflow 3 §3.3), so an axis that is `auto` says no more than a page that sets no
    /// overflow at all: its scrollbar is the one of the viewport and takes nothing from this box.
    pub(super) fn of_viewport(mut self) -> Self {
        let Some([inline, block]) = &self.overflow_axes else {
            return self;
        };
        self.vertical_by_overflow = false;
        if block == "auto" && self.vertical == ScrollbarPresence::Unknown {
            self.vertical = ScrollbarPresence::Absent;
            self.inline_unknown = false;
            self.inline_reasons.clear();
        }
        if inline == "auto" && self.horizontal == ScrollbarPresence::Unknown {
            self.horizontal = ScrollbarPresence::Absent;
            self.block_unknown = false;
            self.block_reasons.clear();
        }
        self
    }

    /// The plan of a box whose vertical scrollbar is that of the viewport, which has its space
    /// in the [`sm::ViewportGutter`] already.
    pub(super) fn without_vertical(mut self) -> Self {
        let horizontal = self.edges.top.max(self.edges.bottom);
        self.taffy_thickness = horizontal;
        self.edges.left = 0.0;
        self.edges.right = 0.0;
        self.content_shift.0 = 0.0;
        self.vertical_by_overflow = false;
        self.vertical = ScrollbarPresence::Absent;
        self.force_vertical_scroll = false;
        self.inline_unknown = false;
        self.inline_reasons.clear();
        self
    }
}

pub(super) fn apply_scrollbar_layout(plan: &ScrollbarLayoutPlan, out: &mut Style) {
    out.scrollbar_width = plan.taffy_thickness as f32;
    if let Some([inline, block]) = &plan.overflow_axes {
        // Taffy reserves the scalar on every axis mapped to Scroll. CSS `auto` only
        // sometimes has a scrollbar; while that presence is unproven, clip the axis like
        // hidden in the solver instead of letting the other axis's proven gutter force a
        // guessed gutter here. Measurements remain blocked by the unresolved evidence.
        let inline = if plan.horizontal != ScrollbarPresence::Present && inline == "auto" {
            "hidden"
        } else {
            inline.as_str()
        };
        let block = if plan.vertical != ScrollbarPresence::Present
            && matches!(block.as_str(), "auto" | "scroll")
        {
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
