//! Every live rule around an element, by the module that names it. The host
//! gives what only it holds; the modules reach each other here, in Rust.
use super::*;

/// A live function of the value readers.
fn reader(given: Js, name: &str) -> Outcome {
    single(given.field("reader"), text(name))
}
fn shared(given: Js) -> Outcome {
    let ports = object([
        ("plan", given.field("control")),
        ("resolve", given.field("resolve")),
        ("serialize", host("serialize")),
        ("number", host("number")),
        ("repeated", bind("modules.repeated", NONE)),
        ("member", bind("modules.member", NONE)),
        ("replace", bind("modules.replace", NONE)),
        ("channels", bind("modules.channels", NONE)),
        ("expandBundles", given.field("expandBundles")),
        ("bundle", bind("modules.bundle", given)),
        ("map", given.field("map")),
        ("kind", given.field("kind")),
        ("lookup", given.field("lookup")),
        ("changeRules", given.field("changeRules")),
        ("stoppedValue", given.field("stoppedValue")),
    ]);
    for name in [
        "place",
        "placed",
        "display",
        "measurement",
        "androidValue",
        "selection",
    ] {
        set(ports, text(name), reader(given, name)?)
    }
    Ok(ports)
}
/// Rules that change the paint and the mask of an Apple view.
fn modifiers(given: Js) -> Outcome {
    let ports = object([
        ("plan", bind("plan", NONE)),
        ("androidValue", reader(given, "androidValue")?),
        ("withLayers", reader(given, "layers")?),
    ]);
    for name in [
        "resolve",
        "definingInput",
        "ruleFor",
        "inputWrites",
        "pathOutline",
        "resolveValues",
    ] {
        set(ports, text(name), given.field(name))
    }
    let replaced = reader(given, "replaced")?;
    let painted = |overlay: bool| {
        let held = list(&[ports, boolean(overlay), replaced]);
        bind("modules.painted", held)
    };
    let mask = list(&[ports, reader(given, "accept")?]);
    Ok(object([
        ("composeModifiers", bind("modules.inner", ports)),
        ("arrangeModifiers", bind("modules.outer", ports)),
        (
            "appleBackgroundRules",
            object([
                ("styledBackground", painted(false)),
                ("paintedOver", painted(true)),
            ]),
        ),
        (
            "appleMaskRules",
            object([("layerMask", bind("modules.mask", mask))]),
        ),
    ]))
}
/// The registry names a duplicate, so the order of the groups is part of it.
fn surroundings(given: Js, ports: Js, found: Js) -> Outcome {
    let callbacks = object([
        ("callback", reader(given, "callback")?),
        ("callbackPlace", reader(given, "callbackPlace")?),
    ]);
    let notches = object([("notchedBar", reader(given, "notch")?)]);
    let groups = array();
    for (module, names) in [
        (
            "appearance",
            &[
                "appleFilterRules",
                "appleImageRules",
                "appleSizeRules",
                "appleStrokeRules",
                "appleViewRules",
                "appleWeightRules",
            ][..],
        ),
        (
            "visual-context",
            &[
                "applePlaceRules",
                "directionRules",
                "edgeRules",
                "transformedColorRules",
            ],
        ),
        (
            "scroll-facts",
            &[
                "androidParentRules",
                "appleAnchorRules",
                "carouselRules",
                "composeDefaultRules",
                "composeRules",
                "insetRules",
                "pairRules",
                "scrollRules",
                "toolbarRules",
            ],
        ),
        (
            "android-context",
            &["androidPartRules", "androidWindowRules"],
        ),
        ("modifiers", &["appleBackgroundRules", "appleMaskRules"]),
    ] {
        for name in names {
            append(groups, found.field(module).field(name))
        }
    }
    append(groups, callbacks);
    append(groups, given.field("flutterRules"));
    for name in ["gtkDesktopRules", "gtkPlaceRules", "gtkSizeRules"] {
        append(groups, found.field("gtk-context").field(name))
    }
    append(groups, notches);
    let world = surrounded::world(
        groups,
        given.field("platforms"),
        spread(
            ports,
            object([
                (
                    "appleChoices",
                    found.field("appearance").field("appleChoices"),
                ),
                (
                    "composeChoices",
                    found.field("android-context").field("composeChoices"),
                ),
                ("gtkValues", found.field("gtk-context").field("gtkValues")),
            ]),
        ),
    )?;
    Ok(object([
        ("withStateBlocks", bind("surrounded.blocks", world)),
        ("withSurroundings", bind("surrounded.facts", world)),
    ]))
}
fn modules(given: Js) -> Outcome {
    let ports = shared(given)?;
    let visual = platforms::visual_tables(ports);
    set(visual, text("grayOf"), bind("modules.gray", NONE));
    let found = object([
        ("appearance", given.field("appearance")),
        ("visual-context", visual),
        ("scroll-facts", scroll::tables(ports)),
        ("android-context", platforms::android_tables(ports)),
        ("gtk-context", platforms::gtk_tables(ports)?),
        ("modifiers", modifiers(given)?),
    ]);
    set(
        found,
        text("surroundings"),
        surroundings(given, ports, found)?,
    );
    Ok(found)
}
/// The host creates the list, with its own error for an invalid length.
fn repeated(count: Js, item: Js) -> Outcome {
    let out = single(host("list"), count)?;
    for i in 0..length(out) {
        set(out, numeric(f64::from(i)), item)
    }
    Ok(out)
}
fn in_record(name: Js, args: Js) -> Outcome {
    if is_object(args) {
        return Ok(boolean(has(args, name)));
    }
    let (name, args) = (string_value(js_string(name)), string_value(js_string(args)));
    Err(type_error(&format!(
        "Cannot use 'in' operator to search for '{name}' in {args}"
    )))
}
fn replaced(pattern: Js, key: Js) -> Outcome {
    member(pattern, "replace")?;
    let key = string_value(js_string(key));
    Ok(text(
        &string_value(js_string(pattern)).replacen('*', &key, 1),
    ))
}
fn channels(value: Js) -> Outcome {
    if is_array(value) {
        return Ok(list(&[at(value, 0), at(value, 1), at(value, 2)]));
    }
    let value = string_value(js_string(value));
    Err(type_error(&format!("{value} is not a list of channels")))
}
pub(super) fn apply(name: &str, held: Js, args: Js) -> Outcome {
    let (a, b) = (at(args, 0), at(args, 1));
    match name {
        "all" => modules(a),
        "repeated" => repeated(a, b),
        "member" => in_record(a, b),
        "replace" => replaced(a, b),
        "channels" => channels(a),
        "bundle" => pair(held.field("lookup"), held.field("bundles"), a),
        "gray" => enter("visual_gray", &[a]),
        "inner" => enter("inner_modifiers", &[a, held]),
        "outer" => enter("outer_modifiers", &[a, held, b]),
        "painted" => {
            let facts = enter("painted_facts", &[a, at(held, 0), at(held, 1)])?;
            single(at(held, 2), facts)
        }
        "mask" => {
            let facts = enter("mask_facts", &[a, at(held, 0)])?;
            single(at(held, 1), facts)
        }
        _ => Err(failure("Error", text("Unknown module step"))),
    }
}
