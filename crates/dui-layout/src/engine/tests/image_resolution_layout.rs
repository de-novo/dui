//! `imageResolution`. Chrome 159 sizes a 20x10 PNG chosen with a density descriptor at
//! 10x5 for `2x` and 40x20 for `0.5x`, and crops it after that (`object-view-box:
//! inset(0 50% 0 0)` on `2x` gives 5x5).

use super::*;
use sm::StyleProperty as P;

fn image(tag: &str, style: Vec<sm::StyleDeclaration>) -> BoxTree {
    let mut image = element("i", tag, vec![]);
    for (name, value) in [("intrinsicWidth", 20), ("intrinsicHeight", 10)] {
        image.props.insert(
            name.to_owned(),
            sm::Expr::Literal {
                value: serde_json::json!(value),
            },
        );
    }
    image.style = style;
    let mut root = element("root", "div", vec![sm::Node::Element(image)]);
    root.style.push(declaration(P::Width, px(200.0)));
    root.style.push(declaration(P::Height, px(160.0)));
    layout_test_tree(root)
}

fn resolution(value: f64) -> sm::StyleDeclaration {
    declaration(P::ImageResolution, sm::StyleValue::Number { value })
}

#[test]
fn the_natural_size_is_the_pixel_size_over_the_resolution() {
    let size = |tree: &BoxTree| {
        let image = box_by_id(tree, "i");
        (image.width, image.height)
    };
    assert_eq!(size(&image("img", vec![resolution(2.0)])), (10.0, 5.0));
    assert_eq!(size(&image("img", vec![resolution(0.5)])), (40.0, 20.0));
    let half = sm::ClipShape::Inset(sm::ClipShapeInset {
        inset: sm::ClipShapeInsets {
            top: sm::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            }
            .into(),
            right: sm::Length {
                value: 50.0,
                unit: sm::LengthUnit::Percent,
            }
            .into(),
            bottom: sm::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            }
            .into(),
            left: sm::Length {
                value: 0.0,
                unit: sm::LengthUnit::Px,
            }
            .into(),
            round: None,
        },
    });
    let crop = declaration(
        P::ImageCrop,
        sm::StyleValue::ClipShape {
            clips: vec![sm::ClipShapeClip {
                shape: half,
                reference_box: None,
            }],
        },
    );
    assert_eq!(size(&image("img", vec![resolution(2.0), crop])), (5.0, 5.0));
}

#[test]
fn other_replaced_elements_report_it() {
    let tree = image("video", vec![resolution(2.0)]);
    let video = box_by_id(&tree, "i");
    assert!(
        video
            .unresolved
            .iter()
            .any(|reason| reason.starts_with("imageResolution")),
        "{video:?}"
    );
}

#[test]
fn a_block_image_keeps_both_given_sides() {
    // Chrome 159: a 20x10 PNG with `display: block; width: 160px; height: 50px` is 160x50,
    // not the 160x80 of its ratio.
    let tree = image(
        "img",
        vec![
            declaration(
                P::Display,
                sm::StyleValue::Keyword {
                    value: "block".into(),
                },
            ),
            declaration(P::Width, px(160.0)),
            declaration(P::Height, px(50.0)),
        ],
    );
    let image = box_by_id(&tree, "i");
    assert_eq!((image.width, image.height), (160.0, 50.0));
}
