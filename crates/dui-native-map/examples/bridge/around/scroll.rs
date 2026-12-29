//! Rules of scrolled, measured and grouped elements. The readers ask the live
//! callbacks of `kits` for placements, item lists and parent changes.
use super::*;
const CAROUSEL: [&str; 1] = ["carouselItems"];
const SCROLL: [&str; 13] = [
    "scrollStart",
    "zeroOffset",
    "pageEnds",
    "fillRemaining",
    "shrinkingHeader",
    "clippedOverlap",
    "collapsingBackground",
    "restingBackground",
    "middleTitle",
    "shrinkingRow",
    "columnsByWidth",
    "crossOrder",
    "sliverStack",
];
const COMPOSE: [&str; 11] = [
    "fitInside",
    "fitOutside",
    "alignPlace",
    "pages",
    "windowBlur",
    "windowWidth",
    "popupPlace",
    "layoutResult",
    "tabPlace",
    "parallax",
    "laterFacts",
];
const PARENT: [&str; 9] = [
    "tableColumns",
    "usualMargins",
    "groupMargins",
    "gridLines",
    "weightSum",
    "largestChild",
    "goneChildren",
    "ignoredGravity",
    "goneSibling",
];
const INSET: [&str; 3] = ["safeArea", "viewLimits", "keyboard"];
const PAIR: [&str; 7] = [
    "clipMode",
    "textScale",
    "imageCenter",
    "decodedSize",
    "boxInLine",
    "lineOfFont",
    "eachRow",
];
const DEFAULTS: [&str; 5] = [
    "chipPadding",
    "searchBarWidth",
    "touchSize",
    "indicatorLine",
    "focusLayer",
];
const ANCHORS: [&str; 4] = ["pointedRect", "shrunkText", "cornerOffset", "scaledCell"];

pub(super) fn tables(ports: Js) -> Js {
    let live = |name: &str| bind(&format!("scroll.{name}"), NONE);
    let dp = object([("unit", text("dp"))]);
    let resolve = live("viewport");
    let items = bind("scroll.items", resolve);
    let viewport = object([
        ("resolve", resolve),
        ("items", items),
        ("dp", dp),
        ("weights", live("weights")),
    ]);
    let compose = object([
        ("display", ports.field("display")),
        ("placed", ports.field("placed")),
        ("select", live("compose")),
        ("page", live("page")),
    ]);
    let parent = object([
        ("select", live("parent")),
        ("columns", live("columns")),
        ("change", live("change")),
        ("dp", dp),
        ("children", live("children")),
    ]);
    let measured = object([
        ("display", ports.field("display")),
        ("placed", ports.field("placed")),
        ("measurement", ports.field("measurement")),
        ("resolve", resolve),
        ("absent", nil()),
        ("optional", live("optional")),
        ("clear", live("clear")),
        ("defaults", live("defaults")),
        ("channels", live("channels")),
        ("isMissing", builtins::bound("moments.isMissing", &[])),
        ("eachRow", live("eachRow")),
        ("drop", live("drop")),
    ]);
    let measures = |names: &[&str]| rules("scroll.measuredRule", measured, names);
    object([
        (
            "carouselRules",
            rules("scroll.viewportRule", viewport, &CAROUSEL),
        ),
        (
            "scrollRules",
            rules("scroll.viewportRule", viewport, &SCROLL),
        ),
        (
            "composeRules",
            rules("scroll.composeRule", compose, &COMPOSE),
        ),
        (
            "androidParentRules",
            rules("scroll.parentRule", parent, &PARENT),
        ),
        ("insetRules", measures(&INSET)),
        ("pairRules", measures(&PAIR)),
        ("toolbarRules", measures(&["selectionToolbar"])),
        ("composeDefaultRules", measures(&DEFAULTS)),
        ("appleAnchorRules", measures(&ANCHORS)),
    ])
}
fn sized(out: Js) -> Outcome {
    if out.yes("invalidLength") {
        return Err(failure("RangeError", text("Invalid array length")));
    }
    Ok(out)
}
fn number(value: Js, name: Js) -> Outcome {
    checked("viewport_number", &[value, name])
}
/// The shares of the items. A hole in the list stays one.
fn weights(given: Js) -> Outcome {
    let name = text("flexWeights");
    let values = single(given, name)?;
    if absent(values) {
        return Ok(NONE);
    }
    mapped(values, "given(...)?", "map", |_, v| number(v, name))
}
fn page(value: Js) -> Js {
    let rest = fresh();
    let size = value.field("pageSize");
    if !absent(value) {
        for key in value.fields() {
            if !equal(key, text("pageSize")) {
                define(rest, key, get(value, key))
            }
        }
    }
    object([("pageSize", size), ("rest", rest)])
}
/// A list of columns, such as `0,2`, or `*` for all of them.
fn columns(value: Js) -> Js {
    if absent(value) || equal(value, text("*")) {
        return value;
    }
    let out = array();
    for part in string_value(js_string(value)).split(',') {
        append(out, numeric(as_number(text(part))))
    }
    out
}
fn each_row(value: Js, rule: Js, like: Js) -> Outcome {
    let out = array();
    let value = or(value, array());
    mapped(value, "(value ?? [])", "flatMap", |i, row| {
        let index = numeric(f64::from(i));
        let rows = checked("measured_row", &[row, index, rule, like])?;
        for row in entries(rows) {
            append(out, row)
        }
        Ok(NONE)
    })?;
    Ok(out)
}
fn channels(value: Js) -> Outcome {
    if !is_array(value) {
        return Ok(NONE);
    }
    mapped(value, "value", "map", |_, v| Ok(numeric(as_number(v))))
}
fn apply_rule(name: &str, held: Js, context: Js) -> Outcome {
    let (rule, kit) = (at(held, 0), at(held, 1));
    let port = |key: &str| kit.field(key);
    match name {
        "viewportRule" => checked(
            "viewport_action",
            &[
                rule,
                context,
                port("resolve"),
                port("items"),
                port("dp"),
                port("weights"),
            ],
        ),
        "composeRule" => checked(
            "compose_view",
            &[
                rule,
                context,
                port("display"),
                port("placed"),
                port("select"),
                port("page"),
                nil(),
            ],
        ),
        "parentRule" => sized(checked(
            "parent_view",
            &[
                rule,
                context,
                port("select"),
                port("columns"),
                port("change"),
                port("dp"),
                port("children"),
            ],
        )?),
        _ => checked("measured_view", &[rule, context, kit]),
    }
}
pub(super) fn apply(name: &str, held: Js, args: Js) -> Outcome {
    let (a, b, c) = (at(args, 0), at(args, 1), at(args, 2));
    match name {
        "number" => number(a, b),
        "viewport" | "compose" => placement(name, a, b),
        "parent" => selection(name, a, b),
        "defaults" => selection("default", a, b),
        "items" => sized(checked("viewport_pages", &[a, b, held])?),
        "weights" => weights(a),
        "page" => Ok(page(a)),
        "columns" => Ok(columns(a)),
        "change" => Ok(bind("scroll.changed", list(&[a, b, c]))),
        "changed" => enter("change_parent", &[at(held, 0), at(held, 1), at(held, 2), a]),
        "children" => mapped(a, "children", "map", |i, child| {
            checked("parent_child", &[child, numeric(f64::from(i)), b, c])
        }),
        "optional" => single(member(a, "ifGiven")?, b),
        "clear" => {
            let value = object([("by", a), ("edges", b)]);
            Ok(or(asked("preparation", text("clear"), value)?, NONE))
        }
        "channels" => channels(a),
        "eachRow" => each_row(a, b, c),
        "drop" => Ok(bind("scroll.dropped", list(&[a, b]))),
        "dropped" => enter("measured_drop", &[at(held, 0), at(held, 1), a]),
        _ => apply_rule(name, held, a),
    }
}
