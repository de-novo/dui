//! Rules of GTK, Android and Apple views. A reader answers with a plan, which
//! becomes a missing fact, a change of each fact, or the facts themselves.
use super::*;
const GTK_SIZES: [&str; 15] = [
    "characters",
    "lines",
    "lineFactor",
    "sameSize",
    "sharedCells",
    "contentSize",
    "fittingColumns",
    "givesWay",
    "panedChange",
    "clippedInParent",
    "measuredOverlay",
    "childRatio",
    "columnWidth",
    "cellWrap",
    "naturalWrap",
];
const GTK_PLACES: [&str; 6] = [
    "pointedBox",
    "partChosen",
    "tabArrows",
    "scrollIndicators",
    "expanderIndent",
    "layerSource",
];
const GTK_DESKTOP: [&str; 12] = [
    "cssRules",
    "partShown",
    "fontLevel",
    "shownPage",
    "layoutObject",
    "textResolution",
    "ownMenubar",
    "menuArrow",
    "shrinkingLabel",
    "alwaysSensitive",
    "treeIndent",
    "iconFile",
];
const ANDROID_PARTS: [&str; 22] = [
    "themed",
    "ratioOfPicture",
    "clippedByLevel",
    "scaledByLevel",
    "statePadding",
    "opticalBounds",
    "iconSpace",
    "stateAnimator",
    "outline",
    "clippedChildren",
    "otherAnchor",
    "barParts",
    "selectorOrder",
    "fadingBars",
    "fastScroll",
    "fastScrollText",
    "fastScrollTrack",
    "plainRows",
    "foundLinks",
    "fontFile",
    "cursorBox",
    "languageLine",
];
const ANDROID_WINDOWS: [&str; 12] = [
    "barBackground",
    "barDivider",
    "leastWidth",
    "floating",
    "behindWindow",
    "windowInDisplay",
    "freeWindow",
    "launcherCells",
    "cutout",
    "betweenBars",
    "splitBar",
    "rightToLeft",
];
const COMPOSE: [&str; 10] = [
    "insets",
    "greatestInsets",
    "hairline",
    "tonalSurface",
    "wallpaper",
    "cells",
    "shiftOfAscent",
    "family",
    "outlineResult",
    "callbackResult",
];
const APPLE_PLACES: [&str; 12] = [
    "scenePadding",
    "unclipped",
    "borderType",
    "disabledText",
    "highlightedText",
    "barButtonFont",
    "viewShadow",
    "strokeOutset",
    "marginInsets",
    "naturalSide",
    "languageSide",
    "renderingAttribute",
];
const DIRECTIONS: [&str; 6] = [
    "ownSides",
    "ownOrder",
    "ownColumns",
    "ownPicture",
    "ownOffset",
    "scrollbarSide",
];

fn gtk_tables(given: Js) -> Outcome {
    let paths = placement("gtk", text("enumPaths"), nil())?;
    let ports = spread(
        given,
        object([
            ("enumPath", bind("platforms.includes", paths)),
            ("reason", bind("platforms.reason", NONE)),
            ("numberOf", bind("scroll.number", NONE)),
            ("uniform", bind("platforms.uniform", NONE)),
        ]),
    );
    let kit = object([("ports", ports), ("dp", object([("unit", text("dp"))]))]);
    let table = |names: &[&str]| rules("platforms.gtk", kit, names);
    Ok(object([
        ("gtkSizeRules", table(&GTK_SIZES)),
        ("gtkPlaceRules", table(&GTK_PLACES)),
        ("gtkDesktopRules", table(&GTK_DESKTOP)),
        ("gtkValues", bind("platforms.gtkValues", kit)),
    ]))
}
fn gtk(name: Js, context: Js, kit: Js, more: &[Js]) -> Outcome {
    let mut args = vec![name, context, kit.field("ports"), nil(), kit.field("dp")];
    args.extend_from_slice(more);
    replied("gtk_context", &args)
}
fn gtk_rule(name: Js, kit: Js, context: Js) -> Outcome {
    let result = gtk(name, context, kit, &[])?;
    if result.yes("error") {
        return Err(missing(result.field("error")));
    }
    if has(result, text("state")) || has(result, text("dpi")) {
        let held = list(&[context, kit, result]);
        return Ok(object([("change", bind("platforms.gtkChange", held))]));
    }
    if result.yes("instead") {
        let map = single(kit.field("ports").field("map"), result.field("instead"))?;
        set(result, text("instead"), map)
    }
    Ok(result)
}
/// Every width is the same one, where NaN equals itself.
fn uniform(widths: Js) -> bool {
    let first = at(widths, 0);
    let nan = |v: Js| is_number(v) && as_number(v).is_nan();
    length(widths) > 0 && entries(widths).all(|v| equal(v, first) || nan(v) && nan(first))
}
fn android_tables(given: Js) -> Js {
    let ports = spread(
        given,
        object([
            ("missing", bind("missing", NONE)),
            ("cycle", bind("platforms.cycle", NONE)),
            ("numberOf", bind("scroll.number", NONE)),
            ("invalidStates", bind("platforms.invalidStates", NONE)),
        ]),
    );
    object([
        (
            "androidPartRules",
            rules("platforms.android", ports, &ANDROID_PARTS),
        ),
        (
            "androidWindowRules",
            rules("platforms.android", ports, &ANDROID_WINDOWS),
        ),
        (
            "composeChoices",
            rules("platforms.compose", ports, &COMPOSE),
        ),
    ])
}
fn android_rule(name: Js, ports: Js, context: Js) -> Outcome {
    let result = replied("android_context", &[name, context, ports, nil()])?;
    if result.yes("error") {
        return Err(missing(result.field("error")));
    }
    let drops = result.yes("drop");
    if !drops && !has(result, text("theme")) {
        return Ok(result);
    }
    let change = bind("platforms.androidChange", list(&[result, ports]));
    Ok(if drops {
        object([("gives", result.field("gives")), ("change", change)])
    } else {
        object([("change", change)])
    })
}
fn visual_tables(ports: Js) -> Js {
    let table = |names: &[&str]| rules("platforms.visual", ports, names);
    let places = table(&APPLE_PLACES);
    let margins = list(&[text("marginInsets"), numeric(0.)]);
    set(places, text("marginInsets"), bind("views.view", margins));
    object([
        ("applePlaceRules", places),
        ("transformedColorRules", table(&["transformedColor"])),
        ("directionRules", table(&DIRECTIONS)),
        ("edgeRules", table(&["constraints", "guides", "anchors"])),
    ])
}
fn visual_rule(name: Js, ports: Js, context: Js) -> Outcome {
    let result = enter("visual_context", &[name, context, ports])?;
    if result.yes("error") {
        return Err(missing(result.field("error")));
    }
    let edit = text("edit");
    if !has(result, edit) {
        return Ok(result);
    }
    let out = fresh();
    for key in result.fields() {
        if !equal(key, edit) {
            define(out, key, get(result, key))
        }
    }
    let held = list(&[name, context, ports, get(result, edit)]);
    set(out, text("change"), bind("platforms.visualChange", held));
    Ok(out)
}
pub(super) fn apply(name: &str, held: Js, a: Js, b: Js) -> Outcome {
    let (first, second) = if is_array(held) {
        (at(held, 0), at(held, 1))
    } else {
        (NONE, NONE)
    };
    match name {
        "tables" if equal(a, text("gtk")) => gtk_tables(b),
        "tables" if equal(a, text("android")) => Ok(android_tables(b)),
        "tables" => Ok(visual_tables(b)),
        "gtk" => gtk_rule(first, second, a),
        "gtkValues" => gtk(text("values"), fresh(), held, &[a]),
        "gtkChange" => gtk(text("change"), first, second, &[at(held, 2), a]),
        "includes" => Ok(boolean(includes(held, a))),
        "uniform" => Ok(boolean(uniform(a))),
        "reason" => {
            let failed = object([("failed", boolean(true)), ("error", a)]);
            if is_missing(failed) {
                Ok(a.field("message"))
            } else {
                Err(failed)
            }
        }
        "android" => android_rule(first, second, a),
        "androidChange" => replied("android_change", &[first, a, second, nil()]),
        "compose" => replied("compose_choice", &[first, a, second, nil()]),
        "cycle" => Err(failure(
            "RangeError",
            text("Maximum call stack size exceeded"),
        )),
        // The reader found no list of states.
        "invalidStates" => {
            member(a, "flatMap")?;
            Err(type_error("states.flatMap is not a function"))
        }
        "visual" => visual_rule(first, second, a),
        "visualChange" => enter("visual_edit", &[first, second, at(held, 2), at(held, 3), a]),
        _ => Err(failure("Error", text("Unknown platform rule"))),
    }
}
