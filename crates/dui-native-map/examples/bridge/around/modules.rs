//! Every live rule around an element, by the module that names it. The host
//! gives what only it holds; the modules reach each other here, in Rust.
use super::*;

/// A live function of an operation that another converter owns.
fn live(operation: &str) -> Js {
    builtins::bound(operation, &[])
}
/// A live function of the value readers.
fn reader(name: &str) -> Js {
    live(&format!("readers.{name}"))
}
fn shared() -> Js {
    let ports = object([
        ("plan", live("plans.control")),
        ("resolve", live("plans.resolve")),
        ("serialize", global("JSON").field("stringify")),
        ("number", global("Number")),
        ("repeated", bind("modules.repeated", NONE)),
        ("member", bind("modules.member", NONE)),
        ("replace", bind("modules.replace", NONE)),
        ("channels", bind("modules.channels", NONE)),
        ("expandBundles", live("plans.expandBundles")),
        ("bundle", live("plans.bundle")),
        ("map", bind("modules.map", NONE)),
        ("kind", bind("modules.kind", NONE)),
        ("lookup", bind("modules.lookup", NONE)),
        ("changeRules", live("catalog.changes")),
        ("stoppedValue", live("moments.stoppedValue")),
    ]);
    for name in [
        "place",
        "placed",
        "display",
        "measurement",
        "androidValue",
        "selection",
    ] {
        set(ports, text(name), reader(name))
    }
    ports
}
/// Rules that change the paint and the mask of an Apple view.
fn modifiers() -> Outcome {
    let ports = object([
        ("plan", bind("plan", NONE)),
        ("androidValue", reader("androidValue")),
        ("withLayers", reader("layers")),
        ("resolve", live("plans.resolve")),
        ("pathOutline", live("drawings.pathOutline")),
        ("definingInput", reader("defining")),
        ("ruleFor", live("styles.ruleFor")),
        ("inputWrites", live("styles.inputWrites")),
        ("resolveValues", live("sdk.resolve")),
    ]);
    let replaced = reader("replaced");
    let painted = |overlay: bool| {
        let held = list(&[ports, boolean(overlay), replaced]);
        bind("modules.painted", held)
    };
    let mask = list(&[ports, reader("accept")]);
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
fn surroundings(found: Js) -> Outcome {
    let callbacks = object([
        ("callback", reader("callback")),
        ("callbackPlace", reader("callbackPlace")),
    ]);
    let notches = object([("notchedBar", reader("notch"))]);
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
    append(groups, content::actions::call("flutter.rules", &[])?);
    for name in ["gtkDesktopRules", "gtkPlaceRules", "gtkSizeRules"] {
        append(groups, found.field("gtk-context").field(name))
    }
    append(groups, notches);
    let choices = fresh();
    for group in [
        found.field("appearance").field("appleChoices"),
        found.field("android-context").field("composeChoices"),
        moving::choices(),
    ] {
        assign(choices, group)
    }
    let world = surrounded::world(
        groups,
        builtins::data("rules/input/native-surroundings.v1.json")?.field("platforms"),
        choices,
        found.field("gtk-context").field("gtkValues"),
    )?;
    Ok(object([
        ("withStateBlocks", bind("surrounded.blocks", world)),
        ("withSurroundings", bind("surrounded.facts", world)),
    ]))
}
fn modules() -> Outcome {
    let ports = shared();
    let visual = platforms::visual_tables(ports);
    set(visual, text("grayOf"), bind("modules.gray", NONE));
    let found = object([
        ("appearance", views::apply("tables", NONE, NONE)?),
        ("visual-context", visual),
        ("scroll-facts", scroll::tables(ports)),
        ("android-context", android::tables()),
        ("gtk-context", platforms::gtk_tables(ports)?),
        ("modifiers", modifiers()?),
    ]);
    set(found, text("surroundings"), surroundings(found)?);
    Ok(found)
}
fn four(color: Js) -> Outcome {
    let parts = builtins::parted(color, 4)?;
    Ok(list(&[
        at(parts, 0),
        at(parts, 1),
        at(parts, 2),
        at(parts, 3),
    ]))
}
pub(super) fn apply(name: &str, held: Js, args: Js) -> Outcome {
    let (a, b) = (at(args, 0), at(args, 1));
    match name {
        "all" => modules(),
        "repeated" => repeated(a, b),
        "member" => in_record(a, b).map(boolean),
        "replace" => replaced(a, b),
        // A color can be any iterable, such as a text or a typed array.
        "channels" => channels(a),
        "map" => builtins::construct(global("Map"), &[a]),
        "lookup" => builtins::method(a, "get", &[b]),
        "kind" => Ok(builtins::kind(a)),
        "gray" => enter("visual_gray", &[four(a)?]),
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
