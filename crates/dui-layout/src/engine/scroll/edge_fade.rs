//! `scrollEdgeEffect: soft`: the content of a scroll container fades out toward an edge it
//! can still scroll past, as an Android `View` fading edge does.
//!
//! Android draws the content, then erases it with a linear gradient from fully erased at
//! the edge to untouched `fadingEdgeLength` inside it, over the padding box less the
//! padding. The length is `ViewConfiguration`'s 12 dp unless set. Only the first half of
//! the side is painted, without rescaling a longer gradient. Each edge's gradient is shortened by its strength: the part of the length
//! the content can still scroll that way, at most one, and an edge whose fade is not longer
//! than one pixel is not drawn
//! (https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/view/View.java
//! `draw`, `ScrollView.getTopFadingEdgeStrength`, `getBottomFadingEdgeStrength`;
//! https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/view/ViewConfiguration.java
//! `FADING_EDGE_LENGTH`). The box's own background and border are drawn before the fade,
//! so they do not fade.

use super::{
    Area, ComputedStyle, Deserialize, Flat, LayoutEnvironment, ScrollPosition, Serialize, keyword,
    sm, value_length_px,
};
use crate::BoxArea;

/// Android `ViewConfiguration.FADING_EDGE_LENGTH`, in dp, which dui takes as CSS pixels.
const DEFAULT_LENGTH: f64 = 12.0;

/// Why an edge effect is not laid out.
pub(super) const HARD_UNDEFINED: &str =
    "scrollEdgeEffect: hard has no public definition of what it draws";
const LENGTH_UNRESOLVED: &str = "scrollEdgeEffectLength: the length could not be resolved";

/// How far the content fades in from each edge of `area`, in CSS pixels. Zero is no fade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EdgeFade {
    /// The faded area, relative to the box: its padding box less its padding.
    pub area: BoxArea,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
    /// Unclipped gradient lengths, clockwise from the top. Only present
    /// when the half-side clip cuts a ramp before it reaches full opacity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradients: Option<[f64; 4]>,
}

/// The fade a scroll container asks for: its full length, before strengths.
#[derive(Clone, Copy, Debug)]
pub(super) enum Fade {
    Soft(f64),
    Reported(&'static str),
}

/// The fade the style asks for, or `None` without an edge effect.
pub(super) fn style(style: &ComputedStyle, env: LayoutEnvironment, font_size: f64) -> Option<Fade> {
    let values = &style.values;
    match keyword(values, sm::StyleProperty::ScrollEdgeEffect) {
        Some("soft") => {}
        Some("hard") => return Some(Fade::Reported(HARD_UNDEFINED)),
        Some(_) | None => return None,
    }
    Some(
        match values.get(&sm::StyleProperty::ScrollEdgeEffectLength) {
            None => Fade::Soft(DEFAULT_LENGTH),
            Some(sm::StyleValue::Keyword { value }) if value == "auto" => {
                Fade::Soft(DEFAULT_LENGTH)
            }
            Some(value) => match value_length_px(value, env, font_size, f64::NAN) {
                Some(length) if length.is_finite() && length >= 0.0 => Fade::Soft(length),
                Some(_) | None => Fade::Reported(LENGTH_UNRESOLVED),
            },
        },
    )
}

/// The fade of the scroll container `item` at `offset`, with its scrollable overflow
/// `extent`.
pub(super) fn of(
    item: &Flat<'_>,
    length: f64,
    offset: ScrollPosition,
    extent: Area,
) -> Option<EdgeFade> {
    let node = item.node;
    let port = Area::scrollport(node);
    let area = Area {
        left: port.left + node.padding.left,
        top: port.top + node.padding.top,
        right: port.right - node.padding.right,
        bottom: port.bottom - node.padding.bottom,
    };
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    // Content is scrolled from one side only, so the other term is zero.
    let before = port.left - extent.left + offset.x;
    let after = extent.right - port.right - offset.x;
    let drawn = |fade: f64| if fade > 1.0 { fade } else { 0.0 };
    let gradients = [
        offset.y,
        after,
        extent.bottom - port.bottom - offset.y,
        before,
    ]
    .map(|room| drawn(room.min(length)));
    let [top, right, bottom, left] = gradients;
    let clips = [
        top.min(height / 2.),
        right.min(width / 2.),
        bottom.min(height / 2.),
        left.min(width / 2.),
    ]
    .map(drawn);
    let [top, right, bottom, left] = clips;
    let fade = EdgeFade {
        area: BoxArea {
            x: area.left - node.x,
            y: area.top - node.y,
            width,
            height,
        },
        top,
        right,
        bottom,
        left,
        gradients: (gradients != clips).then_some(gradients),
    };
    (fade.top + fade.bottom + fade.left + fade.right > 0.0).then_some(fade)
}
