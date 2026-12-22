//! `pixelSnapping` is inherited: a `round` box and everything in it is marked for the
//! painter, and `none` below it stops the rounding there.
use super::*;
use sm::StyleProperty as P;

#[test]
fn a_rounded_box_marks_its_content_until_none() {
    let mut inner = element("inner", "div", Vec::new());
    inner.style = vec![declaration(P::Height, px(10.0))];
    let mut free = element("free", "div", Vec::new());
    free.style = vec![declaration(P::PixelSnapping, keyword("none"))];
    let mut snapped = element(
        "snapped",
        "div",
        vec![sm::Node::Element(inner), sm::Node::Element(free)],
    );
    snapped.style = vec![declaration(P::PixelSnapping, keyword("round"))];
    let tree = layout_test_tree(element("root", "div", vec![sm::Node::Element(snapped)]));
    let marked = |id: &str| box_by_id(&tree, id).pixel_snapped;
    assert_eq!(
        [
            marked("root"),
            marked("snapped"),
            marked("inner"),
            marked("free")
        ],
        [false, true, true, false]
    );
}
