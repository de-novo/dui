//! The copies `repeatedCopies` adds. dui-layout places each copy and gives every box of it
//! the factors its colors and opacity are multiplied by ([`dui_layout::CopyTint`]); the
//! painter multiplies the colors with a colour matrix over the whole copy and the opacity
//! into the copy's boxes.

use crate::color_filter::Matrix;
use dui_layout::BoxNode;

/// The colour matrix of the first box of a copy: its color factors on the diagonal.
pub(super) fn tint(node: &BoxNode) -> Option<Matrix> {
    let tint = node.copy_tint.filter(|tint| tint.root)?;
    let [red, green, blue] = [tint.red, tint.green, tint.blue].map(|part| part as f32);
    Some(Matrix([
        [red, 0.0, 0.0, 0.0],
        [0.0, green, 0.0, 0.0],
        [0.0, 0.0, blue, 0.0],
    ]))
}

/// The opacity a box is painted with. `own` is the opacity of the box with its ancestors in
/// the model, where it has one of its own; the boxes of a copy share their ids with the
/// originals, so the copy's factor comes in at its first box and at every box with an
/// opacity of its own. The parent's opacity already has the factors of the copies around it.
pub(crate) fn copy_opacity(node: &BoxNode, own: Option<f32>, parent: f32) -> f32 {
    let factor = node.copy_tint.map_or(1.0, |tint| match (own, tint.root) {
        (Some(_), _) => tint.opacity * tint.outer_opacity,
        (None, true) => tint.opacity,
        (None, false) => 1.0,
    });
    own.unwrap_or(parent) * factor as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_layout::CopyTint;

    fn node(tint: Option<CopyTint>) -> BoxNode {
        let mut node: BoxNode = serde_json::from_value(serde_json::json!({
            "id": "dot", "kind": "element", "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0,
        }))
        .expect("box");
        node.copy_tint = tint;
        node
    }

    const HALF_RED: CopyTint = CopyTint {
        red: 0.5,
        green: 1.0,
        blue: 1.0,
        opacity: 0.5,
        root: true,
        copy: 1,
        outer_opacity: 1.0,
    };

    #[test]
    fn the_first_box_of_a_copy_holds_its_tint() {
        let matrix = tint(&node(Some(HALF_RED))).expect("matrix");
        assert_eq!(matrix.map([1.0, 1.0, 1.0]), [0.5, 1.0, 1.0]);
        let inner = CopyTint {
            root: false,
            ..HALF_RED
        };
        assert_eq!(tint(&node(Some(inner))), None);
        assert_eq!(tint(&node(None)), None);
    }

    #[test]
    fn the_copy_opacity_comes_in_once() {
        assert_eq!(copy_opacity(&node(Some(HALF_RED)), None, 0.8), 0.4);
        let inner = CopyTint {
            root: false,
            ..HALF_RED
        };
        // A box inside the copy without an opacity of its own takes its parent's.
        assert_eq!(copy_opacity(&node(Some(inner)), None, 0.4), 0.4);
        // One with its own, which the model gave without the copy, takes the factor.
        assert_eq!(copy_opacity(&node(Some(inner)), Some(0.6), 0.4), 0.3);
        assert_eq!(copy_opacity(&node(None), None, 0.7), 0.7);
        // A copy within a copy of half the opacity, which its parent has already.
        let nested = node(Some(CopyTint {
            outer_opacity: 0.5,
            ..HALF_RED
        }));
        assert_eq!(copy_opacity(&nested, None, 0.4), 0.2);
        assert_eq!(copy_opacity(&nested, Some(0.8), 0.4), 0.2);
    }
}
