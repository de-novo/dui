//! `safeAreaInsets`: boxes that extend into the safe area of the screen (SwiftUI
//! `ignoresSafeArea(_:edges:)`, `edgesIgnoringSafeArea(_:)`).
//!
//! The safe area is the viewport less the insets of the environment
//! (`environment.safeArea`, zero when unknown). Layout keeps the box where it put it; a box
//! that ignores the safe area on an edge, and whose edge lies on the safe-area boundary
//! there, grows out to the edge of the viewport, as SwiftUI documents: "the view extends
//! into the safe area". Its content stays in place. The `keyboard` region alone extends
//! nothing, because the environment shows no keyboard.

use super::{
    output::{BoxNode, Size2},
    style_values::keyword,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The edges on which a box ignores the safe area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Ignore {
    top: bool,
    bottom: bool,
    start: bool,
    end: bool,
    rtl: bool,
}

/// How far a box edge may lie from the safe-area boundary and still touch it.
const TOUCH: f64 = 0.5;

impl Ignore {
    /// The edges a computed `safeAreaInsets` value ignores, `None` when it ignores none.
    pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<Self> {
        let words = keyword(values, sm::StyleProperty::SafeAreaInsets)?;
        if words == "auto" || words == "keyboard" || words.starts_with("keyboard ") {
            return None;
        }
        let named = |edge: &str| words.split(' ').any(|word| word == edge);
        let edges = ["top", "bottom", "start", "end"];
        let all = !edges.iter().any(|edge| named(edge));
        Some(Self {
            top: all || named("top"),
            bottom: all || named("bottom"),
            start: all || named("start"),
            end: all || named("end"),
            rtl: keyword(values, sm::StyleProperty::WritingDirection) == Some("rtl"),
        })
    }

    /// Whether the box ignores the left and the right edge of the screen.
    fn sides(self) -> (bool, bool) {
        if self.rtl {
            (self.end, self.start)
        } else {
            (self.start, self.end)
        }
    }
}

/// Grow every box that ignores the safe area out to the viewport on the edges where it
/// touches the safe-area boundary.
pub(super) fn apply(
    root: &mut BoxNode,
    ignores: &BTreeMap<String, Ignore>,
    insets: sm::SafeAreaInsets,
    viewport: Size2,
) {
    if ignores.is_empty() {
        return;
    }
    if let Some(ignore) = ignores.get(&root.id) {
        extend(root, *ignore, insets, viewport);
    }
    for child in &mut root.children {
        apply(child, ignores, insets, viewport);
    }
}

fn extend(node: &mut BoxNode, ignore: Ignore, insets: sm::SafeAreaInsets, viewport: Size2) {
    let touches = |edge: f64, boundary: f64| (edge - boundary).abs() <= TOUCH;
    let (left, right) = ignore.sides();
    if ignore.top && insets.top > 0.0 && touches(node.y, insets.top) {
        node.height += node.y;
        node.y = 0.0;
    }
    let bottom = viewport.height - insets.bottom;
    if ignore.bottom && insets.bottom > 0.0 && touches(node.y + node.height, bottom) {
        node.height = viewport.height - node.y;
    }
    if left && insets.left > 0.0 && touches(node.x, insets.left) {
        node.width += node.x;
        node.x = 0.0;
    }
    let right_edge = viewport.width - insets.right;
    if right && insets.right > 0.0 && touches(node.x + node.width, right_edge) {
        node.width = viewport.width - node.x;
    }
}
