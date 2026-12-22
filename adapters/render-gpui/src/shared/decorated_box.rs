//! The box that borders and backgrounds are painted on, which can differ from the layout box.

use super::{
    clips::with_clip,
    style_values::{Values, frame},
};
use dui_layout::BoxNode;
use gpui::{Bounds, Window, point, px};
use std::borrow::Cow;

/// Gives a box the border and padding widths layout used. Layout resolves percentages and
/// font-relative lengths, snaps border widths and drops those of a side without a style.
pub(super) fn use_edges(values: &mut Values, node: &BoxNode) {
    let (border, padding) = (node.border, node.padding);
    for (name, width) in [
        ("borderTopWidth", border.top),
        ("borderRightWidth", border.right),
        ("borderBottomWidth", border.bottom),
        ("borderLeftWidth", border.left),
        ("paddingTop", padding.top),
        ("paddingBottom", padding.bottom),
        ("paddingStart", padding.left),
        ("paddingEnd", padding.right),
    ] {
        let shorthand = name.starts_with("border") && values.contains_key("borderWidth");
        if width != 0. || shorthand || values.contains_key(name) {
            values.insert(
                name.to_owned(),
                crate::RValue::Length(crate::LengthValue::Px(width as f32)),
            );
        }
    }
}

/// The box that carries the background and borders of `node`: without the captions of a table.
pub(super) fn decorated_box(node: &BoxNode) -> Cow<'_, BoxNode> {
    let Some(area) = node.decoration_area else {
        return Cow::Borrowed(node);
    };
    Cow::Owned(BoxNode {
        x: node.x + area.x,
        y: node.y + area.y,
        width: area.width,
        height: area.height,
        ..node.clone()
    })
}

/// Paints the border of a box everywhere but under the legend of a fieldset (HTML §15.3.13).
pub(super) fn around_legend(
    node: &BoxNode,
    window: &mut Window,
    paint: &mut dyn FnMut(&mut Window),
) {
    let legend = node
        .children
        .first()
        .filter(|child| {
            node.tag.as_deref() == Some("fieldset")
                && node.decoration_area.is_some()
                && child.tag.as_deref() == Some("legend")
        })
        .map(frame);
    let Some(legend) = legend else {
        return paint(window);
    };
    let whole = frame(node);
    let part =
        |left, top, right| Bounds::from_corners(point(left, top), point(right, whole.bottom()));
    for part in [
        part(whole.left(), whole.top(), legend.left()),
        part(legend.left(), legend.bottom(), legend.right()),
        part(legend.right(), whole.top(), whole.right()),
    ] {
        if part.size.width > px(0.0) && part.size.height > px(0.0) {
            with_clip(window, part, Default::default(), &mut *paint);
        }
    }
}
