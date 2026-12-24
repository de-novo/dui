//! The element's own boxes a transform is drawn around (CSS Transforms 1 §6 `fill-box` and
//! `stroke-box`). They depend on the drawn geometry, so they are measured on the parsed
//! drawing of a first pass, in which the element has no transform of its own yet.

use dui_layout::SvgObjectBox;

use super::SvgWalk;

/// Measures the boxes `walk.box_requests` names on the first pass's drawing.
pub(crate) fn measure(tree: &usvg::Tree, walk: &mut SvgWalk) {
    for (id, kind) in std::mem::take(&mut walk.box_requests) {
        let Some(node) = tree.node_by_id(&id) else {
            continue;
        };
        let rect = match kind {
            SvgObjectBox::Fill => node.bounding_box(),
            SvgObjectBox::Stroke => node.stroke_bounding_box(),
        };
        walk.boxes.insert(
            id,
            [rect.x(), rect.y(), rect.width(), rect.height()].map(f64::from),
        );
    }
}

/// The measured box of the element `id` for a transform drawn around `kind`, asking for a
/// measurement when there is none yet.
pub(crate) fn lookup(
    walk: &mut SvgWalk,
    id: Option<&str>,
    kind: Option<SvgObjectBox>,
) -> Option<[f64; 4]> {
    let (id, kind) = id.zip(kind)?;
    let found = walk.boxes.get(id).copied();
    if found.is_none() && !walk.box_requests.iter().any(|(other, _)| other == id) {
        walk.box_requests.push((id.to_owned(), kind));
    }
    found
}
