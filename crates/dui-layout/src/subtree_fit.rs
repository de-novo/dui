//! `subtreeFit`: a whole subtree scaled into its box, as Flutter `FittedBox` and WPF
//! `Viewbox` do.
//!
//! Flutter lays the child out without constraints, keeps the box at its own size, and paints
//! the child under the scale and placement `applyBoxFit` gives for the child size and the box
//! size, both rectangles placed by its alignment (`replacedContentPosition`, the middle by
//! default), and without a clip
//! (https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/rendering/proxy_box.dart
//! `RenderFittedBox`, https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/painting/box_fit.dart
//! `applyBoxFit`). dui lays the child out at its declared size, so the box and its one child
//! need a definite pixel width and height; anything else is reported.
//!
//! The fit runs after layout, and the transform pass paints the child under it after the
//! child's own transform.

use crate::engine::BoxNode;
use crate::transform::{IDENTITY, Matrix4};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

/// Why a subtree is not scaled into its box.
const NOT_ONE_CHILD: &str = "subtreeFit: only a box with exactly one child element is scaled";
const NOT_SIZED: &str =
    "subtreeFit: the box and its child need a definite pixel width and height to fit";

const NOT_SHARES: &str =
    "subtreeFit: the content position is not a share of the free space on both axes";

/// The ways a child is scaled into its box (Flutter `BoxFit`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BoxFit {
    Fill,
    Contain,
    Cover,
    FitWidth,
    FitHeight,
    None,
    ScaleDown,
}

impl BoxFit {
    fn of(keyword: &str) -> Option<Self> {
        Some(match keyword {
            "fill" => Self::Fill,
            "contain" => Self::Contain,
            "cover" => Self::Cover,
            "fit-width" => Self::FitWidth,
            "fit-height" => Self::FitHeight,
            "none" => Self::None,
            "scale-down" => Self::ScaleDown,
            _ => return None,
        })
    }

    /// The part of the child shown and the size it is shown at in the box, for a child of
    /// size `input` in a box of size `output`.
    pub(crate) fn sizes(self, input: (f64, f64), output: (f64, f64)) -> ((f64, f64), (f64, f64)) {
        let (iw, ih) = input;
        let (ow, oh) = output;
        // Whether the box is wider, for its height, than the child.
        let wider = ow / oh > iw / ih;
        match self {
            Self::Fill => (input, output),
            Self::Contain => {
                let shown = if wider {
                    (iw * oh / ih, oh)
                } else {
                    (ow, ih * ow / iw)
                };
                (input, shown)
            }
            Self::Cover => {
                let part = if wider {
                    (iw, iw * oh / ow)
                } else {
                    (ih * ow / oh, ih)
                };
                (part, output)
            }
            Self::FitWidth => {
                if wider {
                    ((iw, iw * oh / ow), output)
                } else {
                    (input, (ow, ih * ow / iw))
                }
            }
            Self::FitHeight => {
                if wider {
                    (input, (iw * oh / ih, oh))
                } else {
                    ((ih * ow / oh, ih), output)
                }
            }
            Self::None => {
                let part = (iw.min(ow), ih.min(oh));
                (part, part)
            }
            Self::ScaleDown => {
                let aspect = iw / ih;
                let mut shown = input;
                if shown.1 > oh {
                    shown = (oh * aspect, oh);
                }
                if shown.0 > ow {
                    shown = (ow, ow / aspect);
                }
                (input, shown)
            }
        }
    }
}

/// The boxes of the model that fit their subtree, and the elements with a definite pixel
/// width and height.
#[derive(Default)]
pub(crate) struct Fits {
    fits: BTreeMap<String, (BoxFit, Option<(f64, f64)>)>,
    sized: BTreeSet<String>,
}

impl Fits {
    pub(crate) fn of(root: &sm::Node) -> Self {
        let mut out = Self::default();
        out.walk(root);
        out
    }

    fn walk(&mut self, node: &sm::Node) {
        let sm::Node::Element(element) = node else {
            node.children().iter().for_each(|child| self.walk(child));
            return;
        };
        // The declarations that hold in every state; a conditional one is not proven.
        let declared = |property: sm::StyleProperty| {
            element
                .style
                .iter()
                .rev()
                .find(|declaration| declaration.property == property)
                .filter(|declaration| declaration.when.is_none())
                .map(|declaration| &declaration.value)
        };
        if let Some(sm::StyleValue::Keyword { value }) = declared(sm::StyleProperty::SubtreeFit)
            && let Some(fit) = BoxFit::of(value)
        {
            let place = declared(sm::StyleProperty::ReplacedContentPosition)
                .map_or(Some((0.5, 0.5)), shares_of);
            self.fits.insert(element.id.clone(), (fit, place));
        }
        let pixels = |property| {
            matches!(
                declared(property),
                Some(sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px | sm::LengthUnit::Dp,
                }) if value.is_finite()
            )
        };
        if pixels(sm::StyleProperty::Width) && pixels(sm::StyleProperty::Height) {
            self.sized.insert(element.id.clone());
        }
        for child in element.visual_children() {
            self.walk(child);
        }
    }

    /// The fit of the child of every fitting box, by the child's id. A box that cannot fit
    /// is reported.
    pub(crate) fn place(&self, node: &mut BoxNode, out: &mut BTreeMap<String, Matrix4>) {
        if let Some((fit, place)) = self.fits.get(&node.id) {
            match place
                .ok_or(NOT_SHARES)
                .and_then(|place| self.matrix(*fit, place, node))
            {
                Ok((child, matrix)) => {
                    out.insert(child, matrix);
                }
                Err(reason) => node.unresolved.push(reason.to_owned()),
            }
        }
        for child in &mut node.children {
            self.place(child, out);
        }
    }

    /// The child of `node` and the matrix that fits it, in the child's own coordinates.
    /// `place` is the share of the free space before the content on each axis.
    fn matrix(
        &self,
        fit: BoxFit,
        place: (f64, f64),
        node: &BoxNode,
    ) -> Result<(String, Matrix4), &'static str> {
        let [child] = node.children.as_slice() else {
            return Err(NOT_ONE_CHILD);
        };
        if !node.text_lines.is_empty() || !node.inline_fragments.is_empty() {
            return Err(NOT_ONE_CHILD);
        }
        if !self.sized.contains(&node.id) || !self.sized.contains(&child.id) {
            return Err(NOT_SIZED);
        }
        let left = node.x + node.border.left + node.padding.left;
        let top = node.y + node.border.top + node.padding.top;
        let output = (
            node.width
                - node.border.left
                - node.border.right
                - node.padding.left
                - node.padding.right,
            node.height
                - node.border.top
                - node.border.bottom
                - node.padding.top
                - node.padding.bottom,
        );
        let input = (child.width, child.height);
        if output.0 <= 0.0 || output.1 <= 0.0 || input.0 <= 0.0 || input.1 <= 0.0 {
            return Err(NOT_SIZED);
        }
        let (part, shown) = fit.sizes(input, output);
        let scale = (shown.0 / part.0, shown.1 / part.1);
        // Both rectangles lie at the place: the part in the child, the shown size in the box.
        let from = ((input.0 - part.0) * place.0, (input.1 - part.1) * place.1);
        let to = (
            left + (output.0 - shown.0) * place.0,
            top + (output.1 - shown.1) * place.1,
        );
        let mut matrix = IDENTITY;
        matrix[0][0] = scale.0;
        matrix[1][1] = scale.1;
        matrix[0][3] = to.0 - child.x - scale.0 * from.0;
        matrix[1][3] = to.1 - child.y - scale.1 * from.1;
        Ok((child.id.clone(), matrix))
    }
}

/// A position that is only a share of the free space on both axes, as Flutter `Alignment` is.
fn shares_of(value: &sm::StyleValue) -> Option<(f64, f64)> {
    let sm::StyleValue::Position { x, y } = value else {
        return None;
    };
    (x.offset.is_none() && y.offset.is_none()).then_some((x.alignment, y.alignment))
}

#[cfg(test)]
mod tests {
    use super::BoxFit;

    #[test]
    fn fits_follow_flutter_apply_box_fit() {
        // A 200x100 child in a 100x100 box, by the definitions of `applyBoxFit`
        // (https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/painting/box_fit.dart).
        let (child, frame) = ((200.0, 100.0), (100.0, 100.0));
        assert_eq!(BoxFit::Fill.sizes(child, frame), (child, frame));
        assert_eq!(BoxFit::Contain.sizes(child, frame), (child, (100.0, 50.0)));
        assert_eq!(BoxFit::Cover.sizes(child, frame), ((100.0, 100.0), frame));
        assert_eq!(BoxFit::FitWidth.sizes(child, frame), (child, (100.0, 50.0)));
        assert_eq!(
            BoxFit::FitHeight.sizes(child, frame),
            ((100.0, 100.0), frame)
        );
        assert_eq!(
            BoxFit::None.sizes(child, frame),
            ((100.0, 100.0), (100.0, 100.0))
        );
        assert_eq!(
            BoxFit::ScaleDown.sizes(child, frame),
            (child, (100.0, 50.0))
        );
        // A child smaller than the box keeps its size under `scaleDown` and `none`.
        let small = (40.0, 20.0);
        assert_eq!(BoxFit::ScaleDown.sizes(small, frame), (small, small));
        assert_eq!(BoxFit::None.sizes(small, frame), (small, small));
        assert_eq!(BoxFit::Contain.sizes(small, frame), (small, (100.0, 50.0)));
    }
}
