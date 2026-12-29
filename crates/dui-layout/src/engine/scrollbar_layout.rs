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
        if width == ScrollbarWidthValue::Unknown {
            unproven.potential(
                indicators,
                "scrollbarWidth: used width keyword is not proven",
            );
            return Self::Unknown;
        }
        let Some(environment) = environment else {
            unproven.potential(
                indicators,
                "scrollbarWidth: scrollbar type is not proven by the environment",
            );
            return Self::Unknown;
        };
        if environment.kind == sm::ScrollbarType::Overlay {
            return Self::Zero;
        }
        if let Some(own) = own {
            return Self::Proven(own);
        }
        let (name, thickness) = if width == ScrollbarWidthValue::Thin {
            ("thin", environment.thin_thickness)
        } else {
            ("auto", environment.auto_thickness)
        };
        if let Some(value) = thickness.filter(|value| value.is_finite() && *value > 0.0) {
            return Self::Proven(value);
        }
        unproven.potential(
            indicators,
            &format!(
                "scrollbarWidth: classic {name} scrollbar thickness is not proven by the environment"
            ),
        );
        Self::Unknown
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

/// The gutter that `scrollbarGutter` of the root element asks of the viewport.
///
/// The property of the root element applies to the viewport and not to its own box (CSS Overflow
/// 3 §3.3), and the viewport scrolls whatever the root's overflow is. The gutter makes the
/// containing block of the page narrower, and with it the viewport units (CSS Values 4 §6.1.2.1),
/// but not the width that media conditions ask for.
#[derive(Clone, Debug, Default)]
pub(super) struct ViewportGutter {
    pub(super) left: f64,
    pub(super) right: f64,
    /// Why its thickness is not proven. It then takes no space.
    pub(super) reasons: Vec<String>,
}

impl ViewportGutter {
    /// None where the root asks for no gutter, or where scrollbars take no space.
    pub(super) fn of(
        (style, env, font_size): (&ComputedStyle, LayoutEnvironment, f64),
        environment: Option<sm::ScrollbarEnvironment>,
        orientation: WritingModeOrientation,
    ) -> Option<Self> {
        let gutter = scrollbar_gutter_value(style);
        let width = scrollbar_width_value(style);
        if gutter == ScrollbarGutterValue::Auto || width == ScrollbarWidthValue::None {
            return None;
        }
        let indicators = Indicators {
            vertical: ScrollbarPresence::Present,
            horizontal: ScrollbarPresence::Absent,
        };
        let own = own_thickness(&style.values, env, font_size);
        let mut unproven = Unproven::default();
        let asked = AskedThickness { width, own };
        let thickness = Thickness::of(asked, environment, indicators, &mut unproven);
        if matches!(thickness, Thickness::Zero) {
            return None;
        }
        if gutter == ScrollbarGutterValue::Unknown {
            unproven.inline("scrollbarGutter: the gutter of the viewport is not proven");
        }
        unproven.presence(indicators, orientation);
        if unproven.inline {
            return Some(Self {
                reasons: unproven.inline_reasons,
                ..Self::default()
            });
        }
        let thickness = thickness.px();
        // Chrome 159 keeps the scrollbar of a page on the right in both directions.
        let both = gutter == ScrollbarGutterValue::StableBothEdges;
        Some(Self {
            left: if both { thickness } else { 0.0 },
            right: thickness,
            reasons: Vec::new(),
        })
    }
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
    ScrollbarLayoutPlan {
        taffy_thickness: reserved.taffy_thickness,
        edges: reserved.edges,
        content_shift: reserved.content_shift,
        vertical: indicators.vertical,
        horizontal: indicators.horizontal,
        overflow_axes,
        force_vertical_scroll,
        inline_unknown: unproven.inline,
        block_unknown: unproven.block,
        inline_reasons: unproven.inline_reasons,
        block_reasons: unproven.block_reasons,
    }
}

impl ScrollbarLayoutPlan {
    /// The plan of a box whose vertical scrollbar is that of the viewport, which has its space
    /// in the [`ViewportGutter`] already.
    pub(super) fn without_vertical(mut self) -> Self {
        let horizontal = self.edges.top.max(self.edges.bottom);
        self.taffy_thickness = horizontal;
        self.edges.left = 0.0;
        self.edges.right = 0.0;
        self.content_shift.0 = 0.0;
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
        let inline = if plan.horizontal == ScrollbarPresence::Unknown && inline == "auto" {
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
