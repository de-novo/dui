//! Bind measured collection plans to the original cells, supplementary views and layout arguments.
//! Only the selected views are copied.
use super::*;
fn node(value: Js) -> bool {
    truth(value) && is_string(value.field("type"))
}
fn row(name: &str, v: Js) -> Js {
    list(&[text(name), v])
}
fn set_value(pair: Js, v: Js) {
    define(pair, numeric(1.), v)
}
fn append_style(found: Js, name: &str, v: Js) {
    append(found.field("style"), row(name, v))
}
pub(super) fn nodes(children: Js) -> Js {
    let out = array();
    for value in entries(children).filter(|v| node(*v)) {
        append(out, value)
    }
    out
}
pub(super) fn layout_args(layout: Js) -> Js {
    let args = layout.field("arguments");
    let out = fresh();
    for key in [
        "minimumItemSize",
        "maximumItemSize",
        "estimatedItemSize",
        "itemSize",
        "scrollDirection",
        "maximumNumberOfColumns",
        "maximumNumberOfRows",
        "minimumInteritemSpacing",
        "minimumLineSpacing",
        "margins",
        "sectionInset",
    ] {
        set(out, text(key), args.field(key));
    }
    out
}
pub(super) fn grid_layout(columns: Js, given: Js) -> Js {
    let args = object([
        ("maximumNumberOfColumns", columns),
        ("minimumItemSize", given.field("minItemSize")),
        ("maximumItemSize", given.field("maxItemSize")),
    ]);
    object([
        ("type", text("NSCollectionViewGridLayout")),
        ("arguments", args),
    ])
}
pub(super) fn apply_layout(found: Js, out: Js, views: Js) -> Outcome {
    if out.yes("view") {
        if truth(views) {
            set(found, text("children"), views);
            append_style(found, "position", text("relative"))
        }
    } else if out.yes("style") {
        let style = array();
        for entry in entries(out.field("style")) {
            let spec = at(entry, 1);
            if spec.yes("track") {
                let tracks = array();
                for _ in 0..builtins::list_length(spec.field("count"))? {
                    append(tracks, builtins::cloned(spec.field("track"))?);
                }
                append(
                    style,
                    list(&[
                        at(entry, 0),
                        object([("kind", text("tracks")), ("tracks", tracks)]),
                    ]),
                );
            } else {
                append(style, entry)
            }
        }
        if out.yes("wrap") {
            append(style, row("height", text("100%")));
            let wrapped = object([
                ("type", text("items")),
                ("declares", style),
                ("children", found.field("children")),
            ]);
            set(found, text("children"), list(&[wrapped]));
        } else {
            extend(found.field("style"), style)
        }
    }
    Ok(NONE)
}
fn same_kind(a: Js, b: Js) -> bool {
    if equal(a, b) {
        return true;
    }
    is_string(a)
        && is_string(b)
        && string_value(a).rsplit('.').next() == string_value(b).rsplit('.').next()
}
fn index(path: Js, i: u32) -> Js {
    let n = get(path, numeric(f64::from(i)));
    if n == NONE { numeric(0.) } else { n }
}
fn supplementary(extras: Js, row: Js) -> Js {
    for extra in entries(extras) {
        let path = extra.field("indexPath");
        if same_kind(extra.field("elementKind"), row.field("kind"))
            && equal(index(path, 0), row.field("section"))
            && equal(index(path, 1), row.field("item"))
        {
            return extra.field("view");
        }
    }
    NONE
}
pub(super) fn ordered_views(order: Js, views: Js, extras: Js) -> Outcome {
    let mut next = 0;
    let children = array();
    for row in entries(order) {
        let view = if row.field("section") == NONE {
            let item = at(views, next);
            next += 1;
            item
        } else {
            let item = supplementary(extras, row);
            if !node(item) {
                let reason = format!(
                    "The view of the kind {} for section {} is not given",
                    string_value(row.field("kind")),
                    string_value(row.field("section"))
                );
                return Err(missing(text(&reason)));
            }
            item
        };
        let declares = array();
        let prior = view.field("declares");
        if prior != NONE && !null(prior) {
            extend(declares, prior)
        }
        extend(declares, row.field("declares"));
        let child = copy(view);
        set(child, text("declares"), declares);
        append(children, child)
    }
    Ok(children)
}
fn cell(entry: Js, cell: Js, height: Js) -> Js {
    let mark = entry.field("mark");
    let shown = if mark == NONE {
        cell
    } else {
        let args = copy(cell.field("arguments"));
        assign(args, mark);
        let shown = copy(cell);
        set(shown, text("arguments"), args);
        shown
    };
    let declares = entry.field("declares");
    let size = at(declares, 1);
    if equal(height, NONE) && size != NONE && equal(at(size, 0), text("height")) {
        set_value(size, NONE)
    }
    object([
        ("type", text("cell")),
        ("declares", declares),
        ("children", list(&[shown])),
    ])
}
pub(super) fn cell_rows(found: Js, cells: Js, out: Js, columns: f64, sizes: [Js; 3]) -> Outcome {
    let [height, across, down] = sizes;
    let placed = array();
    let plans = out.field("cells");
    for i in 0..length(plans) {
        append(placed, cell(at(plans, i), at(cells, i), height))
    }
    let style = out.field("style");
    let row = out.field("row");
    set_value(at(style, length(style) - 1), down);
    set_value(at(row, length(row) - 1), across);
    extend(found.field("style"), style);
    for i in 0..builtins::list_length(out.field("count"))? {
        let start = f64::from(i);
        let children = slice(placed, start * columns, (start + 1.) * columns);
        append(
            found.field("children"),
            object([
                ("type", text("row")),
                ("declares", slice(row, 0., f64::INFINITY)),
                ("children", children),
            ]),
        );
    }
    Ok(NONE)
}

pub(super) fn observed_frames(counts: Js, views: Js) -> Js {
    let framed = entries(views).any(|item| item.field("arguments").yes("frame"));
    let matches = if is_array(counts) {
        // Sparse arrays skip holes. SDK inputs also use JS addition for operands
        // that are not numbers; keep the host's coercion and throwing behavior.
        let mut sum = numeric(0.);
        for i in 0..length(counts) {
            if has(counts, numeric(f64::from(i))) {
                sum = add(sum, at(counts, i))
            }
        }
        equal(sum, numeric(f64::from(length(views))))
    } else {
        false
    };
    object([
        ("framed", boolean(framed)),
        ("matches", boolean(matches)),
        ("scale", numeric(2.)),
    ])
}
pub(super) fn framed(result: Js) -> Js {
    for section in entries(result.field("sections")) {
        let children = array();
        for item in entries(section.field("items")) {
            let entry = object([("z", NONE)]);
            assign(entry, item);
            append(children, entry)
        }
        set(section, text("items"), children)
    }
    result
}
pub(super) fn is_count(v: Js) -> bool {
    finite(v) && as_number(v) >= 0. && as_number(v).fract() == 0.
}
pub(super) fn observed_cells(cells: Js, selected: Js, others: Js) -> Js {
    let result = array();
    for cell in entries(cells) {
        let same = |one| node(one) && deep_equal(one, cell);
        let chosen = same(selected) || entries(others).any(same);
        let highlighted = cell.field("arguments").yes("isHighlighted");
        append(
            result,
            object([
                ("equal", boolean(chosen)),
                ("highlighted", boolean(highlighted)),
            ]),
        )
    }
    result
}
