//! Bind measured collection plans to the original cells, supplementary views
//! and layout arguments. Only the selected views are copied.
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn add(x: Js, y: Js) -> Js;
    pub(super) safe fn deep_equal(x: Js, y: Js) -> bool;
    pub(super) safe fn array_length(x: Js) -> u32;
    pub(super) safe fn is_string(value: Js) -> bool;
    pub(super) safe fn as_number(value: Js) -> f64;
    safe fn clone_value(value: Js) -> Js;
    pub(super) safe fn extend(target: Js, source: Js);
    safe fn slice(value: Js, start: f64, end: f64) -> Js;
    safe fn assign(target: Js, source: Js);
    safe fn byte_length(value: Js) -> usize;
    fn read_bytes(value: Js, target: *mut u8, len: usize);
}
pub(super) fn string_value(value: Js) -> String {
    let mut buffer = vec![0; byte_length(value)];
    // Node fills exactly the negotiated length before returning.
    unsafe { read_bytes(value, buffer.as_mut_ptr(), buffer.len()) }
    String::from_utf8(buffer).unwrap_or_default()
}
fn items(array: Js) -> impl Iterator<Item = Js> {
    (0..length(array)).map(move |i| at(array, i))
}
fn node(value: Js) -> bool {
    truth(value) && is_string(value.field("type"))
}
fn pair(name: &str, v: Js) -> Js {
    list(&[text(name), v])
}
fn set_value(pair: Js, v: Js) {
    set(pair, numeric(1.), v)
}
fn append_style(found: Js, name: &str, v: Js) {
    append(found.field("style"), pair(name, v))
}
#[unsafe(no_mangle)]
pub extern "C" fn collection_items() -> u32 {
    let out = array();
    for value in items(Js(1)).filter(|v| node(*v)) {
        append(out, value)
    }
    out.0
}
#[unsafe(no_mangle)]
pub extern "C" fn layout_args() -> u32 {
    let args = Js(1).field("arguments");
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
    out.0
}
#[unsafe(no_mangle)]
pub extern "C" fn grid_layout() -> u32 {
    let (columns, given) = (Js(1), Js(2));
    let args = object([
        ("maximumNumberOfColumns", columns),
        ("minimumItemSize", given.field("minItemSize")),
        ("maximumItemSize", given.field("maxItemSize")),
    ]);
    object([
        ("type", text("NSCollectionViewGridLayout")),
        ("arguments", args),
    ])
    .0
}
#[unsafe(no_mangle)]
pub extern "C" fn apply_layout() -> u32 {
    let (found, out, views) = (Js(1), Js(2), Js(3));
    if out.yes("view") {
        if truth(views) {
            set(found, text("children"), views);
            append_style(found, "position", text("relative"))
        }
    } else if out.yes("style") {
        let style = array();
        for entry in items(out.field("style")) {
            let spec = at(entry, 1);
            if spec.yes("track") {
                let tracks = array();
                for _ in 0..array_length(spec.field("count")) {
                    append(tracks, clone_value(spec.field("track")));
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
            append(style, pair("height", text("100%")));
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
    0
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
    for extra in items(extras) {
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
#[unsafe(no_mangle)]
pub extern "C" fn ordered_views() -> u32 {
    let (order, views, extras) = (Js(1), Js(2), Js(3));
    let mut next = 0;
    let children = array();
    for row in items(order) {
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
                return object([("error", text(&reason))]).0;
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
    children.0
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
#[unsafe(no_mangle)]
pub extern "C" fn cell_rows() -> u32 {
    let (found, cells, out, columns, height, across, down) =
        (Js(1), Js(2), Js(3), as_number(Js(4)), Js(5), Js(6), Js(7));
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
    for i in 0..array_length(out.field("count")) {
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
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn frame_observations() -> u32 {
    let (counts, views) = (Js(1), Js(2));
    let framed = items(views).any(|item| item.field("arguments").yes("frame"));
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
    .0
}
#[unsafe(no_mangle)]
pub extern "C" fn frame_sources() -> u32 {
    let result = Js(1);
    for section in items(result.field("sections")) {
        let children = array();
        for item in items(section.field("items")) {
            let entry = object([("z", NONE)]);
            assign(entry, item);
            append(children, entry)
        }
        set(section, text("items"), children)
    }
    result.0
}
#[unsafe(no_mangle)]
pub extern "C" fn collection_columns() -> u32 {
    let cols = Js(1);
    boolean(finite(cols) && as_number(cols) >= 0. && as_number(cols).fract() == 0.).0
}
#[unsafe(no_mangle)]
pub extern "C" fn grid_observations() -> u32 {
    let (cells, selected, others) = (Js(1), Js(2), Js(3));
    let result = array();
    for cell in items(cells) {
        let same = |one| node(one) && deep_equal(one, cell);
        let chosen = same(selected) || items(others).any(same);
        let highlighted = cell.field("arguments").yes("isHighlighted");
        append(
            result,
            object([
                ("equal", boolean(chosen)),
                ("highlighted", boolean(highlighted)),
            ]),
        )
    }
    result.0
}
