//! The writing mode of one element and the physical side every logical CSS property
//! names under it (CSS Writing Modes 4 §6 "Abstract box terminology" and CSS Logical
//! Properties 1 §4). Logical and physical spellings of the same side compete in one
//! cascade (CSS Logical 1 §4: "they share the same computed value"), so the set of
//! competing spellings depends on the element's own `writing-mode` and `direction`.

use std::borrow::Cow;
use std::collections::BTreeSet;

/// The block flow direction and line orientation of `writing-mode`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(crate) enum Flow {
    HorizontalTb,
    VerticalRl,
    VerticalLr,
    SidewaysRl,
    SidewaysLr,
}

impl Flow {
    pub(crate) const ALL: [Flow; 5] = [
        Flow::HorizontalTb,
        Flow::VerticalRl,
        Flow::VerticalLr,
        Flow::SidewaysRl,
        Flow::SidewaysLr,
    ];

    /// The computed `writing-mode` keyword. The SVG 1.1 aliases (`lr`, `lr-tb`, `rl`,
    /// `rl-tb`, `tb`, `tb-rl`) compute to the CSS keywords (CSS Writing Modes 4 §3.1.1).
    pub(crate) fn from_keyword(keyword: &str) -> Option<Flow> {
        Some(match keyword.to_ascii_lowercase().as_str() {
            "horizontal-tb" | "lr" | "lr-tb" | "rl" | "rl-tb" => Flow::HorizontalTb,
            "vertical-rl" | "tb" | "tb-rl" => Flow::VerticalRl,
            "vertical-lr" => Flow::VerticalLr,
            "sideways-rl" => Flow::SidewaysRl,
            "sideways-lr" => Flow::SidewaysLr,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(crate) struct WritingMode {
    pub flow: Flow,
    pub rtl: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    fn name(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Right => "right",
            Side::Bottom => "bottom",
            Side::Left => "left",
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Logical {
    BlockStart,
    BlockEnd,
    InlineStart,
    InlineEnd,
}

impl Logical {
    const ALL: [Logical; 4] = [
        Logical::BlockStart,
        Logical::BlockEnd,
        Logical::InlineStart,
        Logical::InlineEnd,
    ];

    fn name(self) -> &'static str {
        match self {
            Logical::BlockStart => "block-start",
            Logical::BlockEnd => "block-end",
            Logical::InlineStart => "inline-start",
            Logical::InlineEnd => "inline-end",
        }
    }

    fn inline(self) -> bool {
        matches!(self, Logical::InlineStart | Logical::InlineEnd)
    }

    fn start(self) -> bool {
        matches!(self, Logical::BlockStart | Logical::InlineStart)
    }
}

impl WritingMode {
    pub(crate) const LTR_HORIZONTAL: WritingMode = WritingMode {
        flow: Flow::HorizontalTb,
        rtl: false,
    };

    pub(crate) fn all() -> impl Iterator<Item = WritingMode> {
        Flow::ALL.into_iter().flat_map(|flow| {
            [false, true]
                .into_iter()
                .map(move |rtl| WritingMode { flow, rtl })
        })
    }

    pub(crate) fn horizontal(self) -> bool {
        self.flow == Flow::HorizontalTb
    }

    /// The physical longhand a model spacing side stands for in this mode. The model names
    /// the left and right margin and padding by their inline start and end in a horizontal
    /// line, so `padding-inline-start` here is the left side of an ltr element and the right
    /// side of an rtl one in every writing mode; other names stand for themselves.
    pub(crate) fn model_side_reference(self, css_property: &str) -> Cow<'_, str> {
        for prefix in ["margin", "padding"] {
            let Some(rest) = css_property.strip_prefix(prefix) else {
                continue;
            };
            let start = match rest {
                "-inline-start" => true,
                "-inline-end" => false,
                _ => continue,
            };
            let side = if start != self.rtl { "left" } else { "right" };
            return Cow::Owned(format!("{prefix}-{side}"));
        }
        Cow::Borrowed(css_property)
    }

    /// CSS Writing Modes 4 §6.4, the abstract-to-physical mapping table.
    pub(crate) fn physical(self, logical: Logical) -> Side {
        let block_start = match self.flow {
            Flow::HorizontalTb => Side::Top,
            Flow::VerticalRl | Flow::SidewaysRl => Side::Right,
            Flow::VerticalLr | Flow::SidewaysLr => Side::Left,
        };
        // `sideways-lr` turns the line so its start is at the bottom (§6.4, note on
        // sideways-lr); every other vertical mode starts the line at the top.
        let inline_start = match (self.flow, self.rtl) {
            (Flow::HorizontalTb, false) => Side::Left,
            (Flow::HorizontalTb, true) => Side::Right,
            (Flow::VerticalRl | Flow::VerticalLr | Flow::SidewaysRl, false)
            | (Flow::SidewaysLr, true) => Side::Top,
            (Flow::VerticalRl | Flow::VerticalLr | Flow::SidewaysRl, true)
            | (Flow::SidewaysLr, false) => Side::Bottom,
        };
        match logical {
            Logical::BlockStart => block_start,
            Logical::BlockEnd => opposite(block_start),
            Logical::InlineStart => inline_start,
            Logical::InlineEnd => opposite(inline_start),
        }
    }

    pub(crate) fn logical(self, side: Side) -> Logical {
        Logical::ALL
            .into_iter()
            .find(|logical| self.physical(*logical) == side)
            .unwrap_or(Logical::BlockStart)
    }
}

fn opposite(side: Side) -> Side {
    match side {
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

fn parse_side(name: &str) -> Option<Side> {
    Side::ALL.into_iter().find(|side| side.name() == name)
}

fn parse_logical(name: &str) -> Option<Logical> {
    Logical::ALL
        .into_iter()
        .find(|logical| logical.name() == name)
}

/// One side of a box family: either a physical side or a logical one.
enum SideName {
    Physical(Side),
    Logical(Logical),
}

fn parse_side_name(name: &str) -> Option<SideName> {
    parse_side(name)
        .map(SideName::Physical)
        .or_else(|| parse_logical(name).map(SideName::Logical))
}

fn resolve(mode: WritingMode, side: SideName) -> Side {
    match side {
        SideName::Physical(side) => side,
        SideName::Logical(logical) => mode.physical(logical),
    }
}

fn axis(logical: Logical) -> &'static str {
    if logical.inline() { "inline" } else { "block" }
}

/// Box-side families: `{prefix}-{top|right|bottom|left}` and
/// `{prefix}-{block|inline}-{start|end}` with the `{prefix}`, `{prefix}-block` and
/// `{prefix}-inline` shorthands (CSS Logical 1 §4.2-§4.5, CSS Scroll Snap 1 §6).
const SPACING_PREFIXES: [&str; 4] = ["margin", "padding", "scroll-margin", "scroll-padding"];

/// The part of a CSS property name after its family: `block-start` of
/// `margin-block-start` in the family `margin`.
fn member<'a>(css_property: &'a str, family: &str) -> Option<&'a str> {
    css_property.strip_prefix(family)?.strip_prefix('-')
}

fn spacing(css_property: &str, mode: WritingMode, out: &mut BTreeSet<String>) -> bool {
    for prefix in SPACING_PREFIXES {
        let Some(rest) = member(css_property, prefix) else {
            continue;
        };
        let Some(side) = parse_side_name(rest) else {
            continue;
        };
        let side = resolve(mode, side);
        let logical = mode.logical(side);
        out.extend([
            css_property.to_owned(),
            format!("{prefix}-{}", side.name()),
            format!("{prefix}-{}", logical.name()),
            prefix.to_owned(),
            format!("{prefix}-{}", axis(logical)),
        ]);
        return true;
    }
    // CSS Logical 1 §4.4: the physical insets have no prefix.
    let side = match css_property {
        "top" | "right" | "bottom" | "left" => parse_side(css_property).map(SideName::Physical),
        _ => member(css_property, "inset")
            .and_then(parse_logical)
            .map(SideName::Logical),
    };
    let Some(side) = side else {
        return false;
    };
    let side = resolve(mode, side);
    let logical = mode.logical(side);
    out.extend([
        css_property.to_owned(),
        side.name().to_owned(),
        format!("inset-{}", logical.name()),
        "inset".to_owned(),
        format!("inset-{}", axis(logical)),
    ]);
    true
}

/// CSS Logical 1 §4.6: `border-{side}-{width|style|color}` and the logical
/// `border-{block|inline}-{start|end}-{part}`.
fn border_side(css_property: &str, mode: WritingMode, out: &mut BTreeSet<String>) -> bool {
    let Some(rest) = css_property.strip_prefix("border-") else {
        return false;
    };
    for part in ["width", "color", "style"] {
        let Some(name) = rest.strip_suffix(part).and_then(|r| r.strip_suffix('-')) else {
            continue;
        };
        let Some(side) = parse_side_name(name) else {
            continue;
        };
        let side = resolve(mode, side);
        let logical = mode.logical(side);
        let axis = axis(logical);
        out.extend([
            css_property.to_owned(),
            format!("border-{}-{part}", side.name()),
            format!("border-{}-{part}", logical.name()),
            format!("border-{}", side.name()),
            format!("border-{}", logical.name()),
            format!("border-{axis}-{part}"),
            format!("border-{axis}"),
        ]);
        return true;
    }
    false
}

/// A box corner named either physically (`top-left`) or logically (`start-end`: the
/// block-axis side first, then the inline-axis side; CSS Logical 1 §4.7).
fn corner(name: &str, mode: WritingMode) -> Option<(Side, Side)> {
    let (first, second) = name.split_once('-')?;
    if let (Some(vertical), Some(horizontal)) = (parse_side(first), parse_side(second)) {
        return (vertical.vertical() && !horizontal.vertical()).then_some((vertical, horizontal));
    }
    let edge = |word: &str| match word {
        "start" => Some(true),
        "end" => Some(false),
        _ => None,
    };
    let (block_start, inline_start) = (edge(first)?, edge(second)?);
    let block = mode.physical(if block_start {
        Logical::BlockStart
    } else {
        Logical::BlockEnd
    });
    let inline = mode.physical(if inline_start {
        Logical::InlineStart
    } else {
        Logical::InlineEnd
    });
    Some(if block.vertical() {
        (block, inline)
    } else {
        (inline, block)
    })
}

fn logical_corner(mode: WritingMode, (vertical, horizontal): (Side, Side)) -> String {
    let (block, inline) = if mode.horizontal() {
        (vertical, horizontal)
    } else {
        (horizontal, vertical)
    };
    let word = |logical: Logical| if logical.start() { "start" } else { "end" };
    format!(
        "{}-{}",
        word(mode.logical(block)),
        word(mode.logical(inline))
    )
}

fn corners(css_property: &str, mode: WritingMode, out: &mut BTreeSet<String>) -> bool {
    for (prefix, suffix, shorthand) in [
        ("border-", "-radius", "border-radius"),
        ("corner-", "-shape", "corner-shape"),
    ] {
        let Some(name) = css_property
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
        else {
            continue;
        };
        let Some(physical) = corner(name, mode) else {
            continue;
        };
        out.extend([
            css_property.to_owned(),
            format!(
                "{prefix}{}-{}{suffix}",
                physical.0.name(),
                physical.1.name()
            ),
            format!("{prefix}{}{suffix}", logical_corner(mode, physical)),
            shorthand.to_owned(),
        ]);
        return true;
    }
    false
}

/// Physical axis pairs: (`horizontal`, `vertical`, `inline`, `block`, shorthands).
const AXES: [(&str, &str, &str, &str, &[&str]); 6] = [
    ("width", "height", "inline-size", "block-size", &[]),
    (
        "min-width",
        "min-height",
        "min-inline-size",
        "min-block-size",
        &[],
    ),
    (
        "max-width",
        "max-height",
        "max-inline-size",
        "max-block-size",
        &[],
    ),
    (
        "overflow-x",
        "overflow-y",
        "overflow-inline",
        "overflow-block",
        &["overflow"],
    ),
    (
        "contain-intrinsic-width",
        "contain-intrinsic-height",
        "contain-intrinsic-inline-size",
        "contain-intrinsic-block-size",
        &["contain-intrinsic-size"],
    ),
    (
        "overscroll-behavior-x",
        "overscroll-behavior-y",
        "overscroll-behavior-inline",
        "overscroll-behavior-block",
        &["overscroll-behavior"],
    ),
];

fn axes(css_property: &str, mode: WritingMode, out: &mut BTreeSet<String>) -> bool {
    for (horizontal, vertical, inline, block, shorthands) in AXES {
        // Whether the property names the physical horizontal axis.
        let is_horizontal = if css_property == horizontal {
            true
        } else if css_property == vertical {
            false
        } else if css_property == inline {
            mode.horizontal()
        } else if css_property == block {
            !mode.horizontal()
        } else {
            continue;
        };
        let physical = if is_horizontal { horizontal } else { vertical };
        let logical = if is_horizontal == mode.horizontal() {
            inline
        } else {
            block
        };
        out.extend([css_property, physical, logical].map(str::to_owned));
        out.extend(shorthands.iter().map(|name| (*name).to_owned()));
        return true;
    }
    false
}

/// Every spelling that sets the same physical box side, corner or axis as
/// `css_property` in `mode`, including `css_property` itself and the shorthands that
/// can carry it. `None` when the property has no logical/physical counterpart.
pub(crate) fn competitors(css_property: &str, mode: WritingMode) -> Option<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    let matched = spacing(css_property, mode, &mut out)
        || border_side(css_property, mode, &mut out)
        || corners(css_property, mode, &mut out)
        || axes(css_property, mode, &mut out);
    matched.then_some(out)
}

/// The competitors in any writing mode: a sound over-approximation for prefilters that
/// must not miss a declaration before the mode is known.
pub(crate) fn competitors_in_any_mode(css_property: &str) -> Option<BTreeSet<String>> {
    let mut out: Option<BTreeSet<String>> = None;
    for mode in WritingMode::all() {
        if let Some(set) = competitors(css_property, mode) {
            out.get_or_insert_with(BTreeSet::new).extend(set);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(flow: Flow, rtl: bool) -> WritingMode {
        WritingMode { flow, rtl }
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_mapping_table_matches_css_writing_modes_4_section_6_4() {
        use Logical::*;
        use Side::*;
        let rows = [
            (Flow::HorizontalTb, false, [Top, Bottom, Left, Right]),
            (Flow::HorizontalTb, true, [Top, Bottom, Right, Left]),
            (Flow::VerticalRl, false, [Right, Left, Top, Bottom]),
            (Flow::VerticalRl, true, [Right, Left, Bottom, Top]),
            (Flow::VerticalLr, false, [Left, Right, Top, Bottom]),
            (Flow::VerticalLr, true, [Left, Right, Bottom, Top]),
            (Flow::SidewaysRl, false, [Right, Left, Top, Bottom]),
            (Flow::SidewaysRl, true, [Right, Left, Bottom, Top]),
            (Flow::SidewaysLr, false, [Left, Right, Bottom, Top]),
            (Flow::SidewaysLr, true, [Left, Right, Top, Bottom]),
        ];
        for (flow, rtl, sides) in rows {
            let m = mode(flow, rtl);
            assert_eq!(
                [BlockStart, BlockEnd, InlineStart, InlineEnd].map(|l| m.physical(l)),
                sides,
                "{flow:?} rtl={rtl}"
            );
        }
    }

    #[test]
    fn rtl_pairs_the_inline_start_with_the_right_side() {
        let rtl = mode(Flow::HorizontalTb, true);
        assert_eq!(
            competitors("margin-left", rtl),
            Some(set(&[
                "margin",
                "margin-inline",
                "margin-inline-end",
                "margin-left"
            ]))
        );
        assert_eq!(
            competitors("padding-inline-start", rtl),
            Some(set(&[
                "padding",
                "padding-inline",
                "padding-inline-start",
                "padding-right"
            ]))
        );
        assert_eq!(
            competitors("left", rtl),
            Some(set(&["inset", "inset-inline", "inset-inline-end", "left"]))
        );
        assert_eq!(
            competitors("border-left-width", rtl),
            Some(set(&[
                "border-inline",
                "border-inline-end",
                "border-inline-end-width",
                "border-inline-width",
                "border-left",
                "border-left-width",
            ]))
        );
        assert_eq!(
            competitors("border-top-left-radius", rtl),
            Some(set(&[
                "border-radius",
                "border-start-end-radius",
                "border-top-left-radius"
            ]))
        );
        assert_eq!(
            competitors("corner-bottom-right-shape", rtl),
            Some(set(&[
                "corner-bottom-right-shape",
                "corner-end-start-shape",
                "corner-shape"
            ]))
        );
    }

    #[test]
    fn vertical_modes_swap_the_size_and_overflow_axes() {
        let vrl = mode(Flow::VerticalRl, false);
        assert_eq!(
            competitors("width", vrl),
            Some(set(&["block-size", "width"]))
        );
        assert_eq!(
            competitors("overflow-x", vrl),
            Some(set(&["overflow", "overflow-block", "overflow-x"]))
        );
        assert_eq!(
            competitors("margin-top", vrl),
            Some(set(&[
                "margin",
                "margin-inline",
                "margin-inline-start",
                "margin-top"
            ]))
        );
        assert_eq!(
            competitors("border-start-start-radius", vrl),
            Some(set(&[
                "border-radius",
                "border-start-start-radius",
                "border-top-right-radius"
            ]))
        );
    }

    #[test]
    fn the_any_mode_set_covers_every_mode() {
        let any = competitors_in_any_mode("margin-left").unwrap_or_default();
        for name in [
            "margin-inline-start",
            "margin-inline-end",
            "margin-block-start",
            "margin-block-end",
        ] {
            assert!(any.contains(name), "{name}");
        }
        assert!(competitors_in_any_mode("color").is_none());
    }
}
