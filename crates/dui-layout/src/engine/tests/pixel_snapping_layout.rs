//! `pixelSnapping` is inherited: a box and everything in it is marked for the painter with
//! its value, until a box inside has its own.
use super::*;
use crate::PixelSnapping;
use sm::StyleProperty as P;

#[test]
fn a_box_marks_its_content_until_another_value() {
    let mut inner = element("inner", "div", Vec::new());
    inner.style = vec![declaration(P::Height, px(10.0))];
    let mut free = element("free", "div", Vec::new());
    free.style = vec![declaration(P::PixelSnapping, keyword("none"))];
    let mut snapped = element(
        "snapped",
        "div",
        vec![sm::Node::Element(inner), sm::Node::Element(free)],
    );
    snapped.style = vec![declaration(P::PixelSnapping, keyword("half-down"))];
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(snapped)]));
    let marked = |id: &str| box_by_id(&tree, id).pixel_snapping;
    assert_eq!(
        [
            marked("root"),
            marked("snapped"),
            marked("inner"),
            marked("free")
        ],
        [
            PixelSnapping::Auto,
            PixelSnapping::HalfDown,
            PixelSnapping::HalfDown,
            PixelSnapping::None
        ]
    );
}
