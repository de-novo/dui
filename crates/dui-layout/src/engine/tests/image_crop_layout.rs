//! `imageCrop` (CSS Images 5 object-view-box). Expected sizes were measured in Chrome 159
//! with a 20x10 PNG.

use super::*;
use crate::engine::table::BoxArea;
use sm::StyleProperty as P;

fn crop(shape: sm::ClipShape, width: Option<f64>) -> BoxTree {
    let mut image = element("i", "img", vec![]);
    for (name, value) in [("intrinsicWidth", 20), ("intrinsicHeight", 10)] {
        image.props.insert(
            name.to_owned(),
            sm::Expr::Literal {
                value: serde_json::json!(value),
            },
        );
    }
    image.style.push(declaration(
        P::ImageCrop,
        sm::StyleValue::ClipShape {
            clips: vec![sm::ClipShapeClip {
                shape,
                reference_box: None,
            }],
        },
    ));
    if let Some(width) = width {
        image.style.push(declaration(P::Width, px(width)));
    }
    let mut root = element("root", "div", vec![sm::Node::Element(image)]);
    root.style.push(declaration(P::Width, px(200.0)));
    layout_test_tree(root)
}

fn length(value: f64, unit: sm::LengthUnit) -> sm::LengthSum {
    sm::Length { value, unit }.into()
}

fn inset(
    top: sm::LengthSum,
    right: sm::LengthSum,
    bottom: sm::LengthSum,
    left: sm::LengthSum,
) -> sm::ClipShape {
    sm::ClipShape::Inset(sm::ClipShapeInset {
        inset: sm::ClipShapeInsets {
            top,
            right,
            bottom,
            left,
            round: None,
        },
    })
}

#[test]
fn the_view_box_is_the_natural_size_and_is_kept_for_the_painter() {
    use sm::LengthUnit::{Percent, Px};
    let zero = || length(0.0, Px);
    // `inset(0 50% 0 0)`: Chrome lays out 10x10.
    let tree = crop(inset(zero(), length(50.0, Percent), zero(), zero()), None);
    let image = box_by_id(&tree, "i");
    assert_eq!((image.width, image.height), (10.0, 10.0));
    assert_eq!(
        image.image_view_box,
        Some(BoxArea {
            x: 0.0,
            y: 0.0,
            width: 0.5,
            height: 1.0
        })
    );
    // `xywh(5px 2px 10px 6px)` with `width: 40px`: Chrome lays out 40x24.
    let tree = crop(
        sm::ClipShape::Xywh(sm::ClipShapeXywh {
            xywh: sm::ClipShapeXywhRect {
                x: length(5.0, Px),
                y: length(2.0, Px),
                width: length(10.0, Px),
                height: length(6.0, Px),
                round: None,
            },
        }),
        Some(40.0),
    );
    let image = box_by_id(&tree, "i");
    assert_eq!((image.width, image.height), (40.0, 24.0));
    assert_eq!(
        image.image_view_box,
        Some(BoxArea {
            x: 0.25,
            y: 0.2,
            width: 0.5,
            height: 0.6
        })
    );
    // An empty view box (`inset(1em 0 0 0)` on a 10px tall image) is ignored: 20x10.
    let tree = crop(
        inset(length(1.0, sm::LengthUnit::Em), zero(), zero(), zero()),
        None,
    );
    let image = box_by_id(&tree, "i");
    assert_eq!((image.width, image.height), (20.0, 10.0));
    assert_eq!(image.image_view_box, None);
}
