//! Fixed strokes (SVG 2 §13.1 `vector-effect: non-scaling-stroke`): the outline is
//! stroked in the host coordinate space, so neither the view box nor a transform scales
//! the stroke width or its dashes. The sibling strokes the outline mapped to the
//! drawing's root space, under the inverse of that mapping.

use std::collections::BTreeMap;

use super::SvgWalk;
use super::stroke_apart;

/// Takes a fixed stroke off the element and returns the sibling that draws it, or asks
/// the first pass to measure the outline.
pub(super) fn split(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    dom_id: Option<&str>,
    walk: &mut SvgWalk,
) -> Option<String> {
    let fixed = attrs
        .remove("vector-effect")
        .is_some_and(|value| value.trim() == "non-scaling-stroke");
    if !fixed || !stroke_apart::stroked(attrs) {
        return None;
    }
    if let Some(reason) = stroke_apart::refusal(tag, attrs) {
        walk.issues
            .push(("strokeScaling".into(), format!("a fixed stroke {reason}")));
        return None;
    }
    let Some(id) = dom_id else {
        walk.issues.push((
            "strokeScaling".into(),
            "the element with a fixed stroke cannot be measured".into(),
        ));
        return None;
    };
    let Some((path, to_root)) = walk.outlines.get(id).cloned() else {
        stroke_apart::request(walk, id);
        return None;
    };
    let (Some(data), Some(back)) = (path.transform(to_root), to_root.invert()) else {
        walk.issues.push((
            "strokeScaling".into(),
            "the outline of the fixed stroke cannot be mapped to the root".into(),
        ));
        return None;
    };
    let own = stroke_apart::own_transform(attrs);
    let stroke = stroke_apart::take_stroke(attrs, 1.0);
    // Under the element's own transform, root space comes back through the inverse of
    // the element's whole mapping to root space.
    Some(format!(
        "<g{own}><g transform=\"matrix({} {} {} {} {} {})\"><path d=\"{}\" fill=\"none\"{stroke}/></g></g>",
        back.sx,
        back.ky,
        back.kx,
        back.sy,
        back.tx,
        back.ty,
        stroke_apart::path_data(&data)
    ))
}
