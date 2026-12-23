//! The shapes of the values in the style table.

use super::value::SimpleValue;

/// The `will-change` entries that change a frame, in model order: those that make a
/// containing block for positioned descendants or a stacking context (CSS Will Change 1
/// §2.1). Measured in Chrome 159: every entry before `position` contains absolutely and fixed
/// positioned boxes, `position` only absolutely positioned ones.
pub const WILL_CHANGE: &[&[&str]] = &[
    &["transform"],
    &["translate"],
    &["rotate"],
    &["scale"],
    &["perspective"],
    &["transform-style"],
    &["offset-path"],
    &["filter"],
    &["backdrop-filter"],
    &["contain"],
    &["position"],
    &["view-transition-name"],
    &["-webkit-box-reflect"],
    &["opacity"],
    &["isolation"],
    &["mix-blend-mode"],
    &["clip-path"],
    &["mask"],
    &["z-index"],
];

/// A `placementArea` cell span: the vertical, then the horizontal track words of CSS Anchor
/// Positioning 1 §3.1, or the block, then the inline words. Each word picks the start, center or
/// end track of its axis or spans two or all three. Physical and logical words do not mix.
pub const PLACEMENT_AREA: &[&[&str]] = &[
    &[
        "top",
        "center",
        "bottom",
        "span-top",
        "span-bottom",
        "span-all",
        "block-start",
        "block-end",
        "span-block-start",
        "span-block-end",
    ],
    &[
        "left",
        "center",
        "right",
        "span-left",
        "span-right",
        "span-all",
        "inline-start",
        "inline-end",
        "span-inline-start",
        "span-inline-end",
    ],
];

/// The CSS Anchor Positioning 1 §5.1 try tactics: mirror the block axis, the inline axis, swap
/// the axes, mirror the horizontal or the vertical axis.
const TACTICS: &[&str] = &[
    "flip-block",
    "flip-inline",
    "flip-start",
    "flip-x",
    "flip-y",
];

/// The try tactics of one `placementFallbacks` entry. They apply in the written order, which
/// matters once `flip-start` swaps the axes (measured in Chrome 159).
pub const PLACEMENT_TACTICS: &[&[&str]] = &[TACTICS, TACTICS, TACTICS, TACTICS, TACTICS];

/// The horizontal, then vertical alignment of `initialScrollPosition`.
pub(super) const SCROLL_POSITIONS: &[&str] = &[
    "start start",
    "start center",
    "start end",
    "center start",
    "center center",
    "center end",
    "end start",
    "end center",
    "end end",
];

/// The block-axis, then inline-axis value of `scrollSnapAlign`.
pub const SNAP_ALIGNMENTS: &[&str] = &[
    "none none",
    "none start",
    "none end",
    "none center",
    "start none",
    "start start",
    "start end",
    "start center",
    "end none",
    "end start",
    "end end",
    "end center",
    "center none",
    "center start",
    "center end",
    "center center",
];

/// CSS Scroll Snap 1 §6.1: `auto | <length-percentage [0,∞]>`, percentages of the scrollport.
/// `initialScrollOffsetX` and `initialScrollOffsetY` take the same values.
pub(super) const SCROLL_PADDING: SimpleValue = SimpleValue::Length {
    negative: false,
    percent: true,
    keywords: &["auto"],
};

/// CSS Scroll Snap 1 §6.2: `<length>`, which may be negative.
pub(super) const SCROLL_MARGIN: SimpleValue = SimpleValue::Length {
    negative: true,
    percent: false,
    keywords: &[],
};

pub(super) const SIGNED_LENGTH: SimpleValue = SimpleValue::Length {
    negative: true,
    percent: true,
    keywords: &[],
};

pub(super) const UNIT_INTERVAL: SimpleValue = SimpleValue::Number {
    min: 0.0,
    max: 1.0,
    integer: false,
    keywords: &[],
};
