//! The frames that a compositional layout of AppKit or UIKit gives the items,
//! headers and badges of a collection view of a known size: sections under each
//! other, groups in a section, items in a group. Checked against the frames that
//! NSCollectionView answers for the same layouts (macOS 26.5):
//! - The last group of a section keeps the spaces that it has when it is full.
//! - A header of a section stands outside its insets, and one that reaches over
//!   the start of the section moves the items down.
//! - Every frame ends on a pixel, and no badge shows that stands beside the content.
use super::*;

fn appearance(family: &str, value: Js) -> Outcome {
    resolved(object([("family", text(family))]), value)
}
/// An explicitly shared anchor has one offset. The host compares the anchors
/// while it serializes the layout, because their identity is lost on the wire.
fn placement(action: &str, value: Js) -> Outcome {
    let request = object([("placement", text(action)), ("value", value)]);
    let result = pair(builtins::host("call"), request, builtins::host("anchor"))?;
    let error = result.field("error");
    if truth(error) {
        Err(missing(error))
    } else {
        Ok(result)
    }
}
fn frames(layout: Js, counts: Js, view: Js, scale: Js) -> Outcome {
    let scale = if scale == NONE { numeric(2.) } else { scale };
    let value = object([
        ("layout", layout),
        ("counts", counts),
        ("view", view),
        ("scale", scale),
    ]);
    projected("frame_sources", &[placement("frames", value)?])
}
fn compositional(layout: Js, items: Js, view: Js, given: Js) -> Outcome {
    let mut counts = given.field("numberOfItems");
    if counts == NONE {
        counts = list(&[numeric(f64::from(length(items)))])
    }
    let mut extras = given.field("supplementaryViews");
    if extras == NONE {
        extras = array()
    }
    let facts = projected("frame_observations", &[counts, items])?;
    let value = object([
        ("layout", layout),
        ("counts", counts),
        ("view", pick(view, ["width", "height"])),
    ]);
    let order = placement("collectionViews", spread(value, facts))?;
    if !truth(order) {
        return Ok(NONE);
    }
    let views = projected("ordered_views", &[order, items, extras])?;
    let error = views.field("error");
    if truth(error) {
        Err(missing(error))
    } else {
        Ok(views)
    }
}
fn place(found: Js, layout: Js, given: Js) -> Outcome {
    let items = projected("collection_items", &[found.field("children")])?;
    let args = projected("layout_args", &[layout])?;
    let framed = entries(items).any(|item| item.field("arguments").yes("frame"));
    let out = appearance(
        "collection",
        object([
            ("type", layout.field("type")),
            ("args", args),
            ("count", numeric(f64::from(length(items)))),
            ("frame", given.field("frame")),
            ("framed", boolean(framed)),
            (
                "background",
                boolean(valid_node(given.field("backgroundView"))),
            ),
        ]),
    )?;
    if !truth(out) {
        return Ok(no());
    }
    if out.yes("invalidInset") {
        return Err(unreadable("Cannot read properties of null (reading 'top')"));
    }
    let view = out.field("view");
    let views = if truth(view) {
        compositional(layout, items, view, given)?
    } else {
        NONE
    };
    projected("apply_layout", &[found, out, views])?;
    Ok(NONE)
}
fn own_size(found: Js, frame: Js) -> Outcome {
    let request = object([("own", boolean(true)), ("frame", frame)]);
    let style = appearance("collection", request)?;
    if !truth(style) {
        return Ok(no());
    }
    extend(found.field("style"), style);
    Ok(NONE)
}
fn laid_in(found: Js, columns: Js, rule: Js, given: Js) -> Outcome {
    if !truth(projected("collection_columns", &[columns])?) {
        return Ok(no());
    }
    if truth(get(given, rule.field("laidIn"))) {
        return Ok(NONE);
    }
    let layout = projected("grid_layout", &[columns, given])?;
    place(found, layout, given)
}
fn grid(found: Js, cells: Js, rule: Js, given: Js) -> Outcome {
    let or = |key: &str, usual: Js| {
        let value = given.field(key);
        if value == NONE { usual } else { value }
    };
    let columns = or("numberOfColumns", numeric(1.));
    let size = builtins::parted(or("cellSize", array()), 2)?;
    let apart = or("intercellSpacing", rule.field("apart"));
    if apart == NONE {
        return Err(unreadable("rule.apart is not iterable"));
    }
    let apart = builtins::parted(apart, 2)?;
    let (width, height) = (at(size, 0), at(size, 1));
    let (across, down) = (at(apart, 0), at(apart, 1));
    let some = as_number(columns) > 0.;
    if !is_array(cells) || !populated(cells).all(|(_, cell)| valid_node(cell)) || !some {
        return Ok(no());
    }
    let selected = builtins::items(
        or("selectedCells", array()),
        "selectedCells is not iterable",
        None,
    )?;
    let backdrop = rule.field("backdrop");
    let facts = projected(
        "grid_observations",
        &[cells, given.field("selectedCell"), selected],
    )?;
    let count = numeric(as_number(columns));
    let out = appearance(
        "grid",
        object([
            ("rule", rule),
            ("cells", facts),
            ("columns", count),
            ("row", given.field("selectedRow")),
            ("column", given.field("selectedColumn")),
            ("width", width),
            ("height", height),
            ("across", across),
            ("down", down),
            ("mode", given.field("mode")),
            ("fill", get(given, rule.field("fills"))),
            ("draw", get(given, backdrop.field("when"))),
            ("color", get(given, backdrop.field("color"))),
        ]),
    )?;
    projected(
        "cell_rows",
        &[found, cells, out, count, height, across, down],
    )?;
    Ok(NONE)
}
pub(super) fn apply(op: &str, [a, b, c, d, _]: [Js; 5]) -> Outcome {
    let (rule, given) = (c.field("rule"), c.field("given"));
    match op {
        "frames" => frames(a, b, c, d),
        "ownSize" => own_size(a, b),
        "laidOut" if valid_node(b) => place(a, b, given),
        "laidOut" => Ok(no()),
        "laidIn" => laid_in(a, b, rule, given),
        "grid" => grid(a, b, rule, given),
        _ => Err(unknown(op)),
    }
}
