//! Stack item, badges, section headers and global headers in paint order.
//! The host owns the supplementary view handles and reads only the ones
//! actually referenced by visible frames.
use super::*;

fn placed(entry: &F) -> F {
    let frame = entry.at("frame");
    let pair = |k: &str, value: F| F::List(vec![text(k), value]);
    let mut declares = vec![pair("position", text("absolute"))];
    for (k, field) in [
        ("left", "x"),
        ("top", "y"),
        ("width", "width"),
        ("height", "height"),
    ] {
        declares.push(pair(k, frame.at(field).clone()))
    }
    if val(entry, "z") != 0. {
        declares.push(pair("zIndex", entry.at("z").clone()))
    }
    obj([("declares", F::List(declares))])
}
fn extra(entry: &F, section: usize, item: usize) -> F {
    let mut plan = placed(entry);
    plan.put("kind", entry.at("kind").clone());
    plan.put("section", n(section as f64));
    plan.put("item", n(item as f64));
    plan
}
pub(super) fn views(v: &F) -> Result<F> {
    let a = args(v.at("layout"));
    let known = std::iter::once(a.at("section"))
        .chain(a.at("sectionProvider").items())
        .any(|s| args(s).at("group").string("type").is_some());
    if !known || yes(v, "framed") {
        return Ok(F::Null);
    }
    let view = v.at("view");
    if val(view, "width") <= 0. || val(view, "height") <= 0. {
        return Err("The frames of the layout follow from the size of the collection view, which its `frame` gives".into());
    }
    if !yes(v, "matches") {
        return Err(
            "The sections do not have as many items as the collection view has views".into(),
        );
    }
    let frames = place(v)?;
    let mut out = Vec::new();
    for (section, group) in frames.at("sections").items().iter().enumerate() {
        for (item, entry) in group.at("items").items().iter().enumerate() {
            out.push(placed(entry));
            out.extend(
                entry
                    .at("badges")
                    .items()
                    .iter()
                    .map(|badge| extra(badge, section, item)),
            );
        }
        let mut counts = std::collections::BTreeMap::new();
        for header in group.at("headers").items() {
            let i = counts.entry(header.string("kind")).or_insert(0);
            out.push(extra(header, section, *i));
            *i += 1;
        }
    }
    out.extend(
        frames
            .at("headers")
            .items()
            .iter()
            .map(|header| extra(header, 0, 0)),
    );
    Ok(F::List(out))
}
