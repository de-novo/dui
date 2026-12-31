//! Frames of embedded documents keep the default object size, also as block-level boxes in
//! a narrower container.

use super::*;
use sm::StyleProperty as P;

/// An iframe with `frame_style` in a 160px container.
fn framed(frame_style: Vec<sm::StyleDeclaration>) -> BoxTree {
    let mut frame = element("frame", "iframe", vec![]);
    frame.style.extend(frame_style);
    let mut root = element("root", "div", vec![sm::Node::Element(frame)]);
    root.style.push(declaration(P::Width, px(160.0)));
    layout_test_tree(root)
}

fn size(tree: &BoxTree) -> (f64, f64) {
    let frame = box_by_id(tree, "frame");
    (frame.width, frame.height)
}

#[test]
fn a_block_frame_keeps_its_natural_width_past_its_container() {
    // A sound player is replaced as well.
    let mut audio = element("audio", "audio", vec![]);
    audio.style.push(declaration(P::Display, keyword("block")));
    let mut root = element("root", "div", vec![sm::Node::Element(audio)]);
    root.style.push(declaration(P::Width, px(160.0)));
    assert_eq!(box_by_id(&layout_test_tree(root), "audio").width, 300.0);
    for style in [
        vec![declaration(P::Display, keyword("block"))],
        vec![
            declaration(P::Display, keyword("block")),
            declaration(P::Width, keyword("auto")),
            declaration(P::Height, keyword("auto")),
        ],
    ] {
        assert_eq!(size(&framed(style)), (300.0, 150.0));
    }
}
