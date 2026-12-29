//! Toolbars, the navigation drawer, sheets and the rows of a list.
use super::*;
use bar_cut::*;

/// A bar below a page has a button at its start and then its actions, each as wide as a finger.
fn bottom_parts(root: Js, facts: Facts) -> Result<(), Js> {
    let id = "toolbar.bottom";
    let button = facts.view(id, "AppCompatImageButton", 0)?;
    let actions = facts.view(id, "ActionMenuView", 0)?;
    let start = root.need("style").need("paddingStart");
    agrees(start, button.need("x"), "the start of the bar")?;
    let end = number(button, "x") + number(button, "width");
    agrees(end, actions.need("x"), "the actions follow the button")?;
    let parts = js!([
        {
            name: "leading",
            only: ["slot:leading"],
            style: { alignItems: "center", justifyContent: "center", minWidth: button.need("width") },
            slot: "leading",
        },
        { name: "actions", only: ["slot:actions"], style: { alignItems: "center" }, slot: "actions" },
        ..root.need("parts"),
    ]);
    put(root, "parts", parts);
    Ok(())
}

/// `BottomAppBar.Legacy` paints a shadow of its own, has its actions at its end, and a cut around a
/// button with corners, whose middle stands 12dp over the edge of the bar.
const LEGACY: &str = "variant:bottom-legacy";
pub(super) fn legacy_cut() -> Cut {
    Cut::new(56., 16., 6., 4., 12.)
}
fn legacy_bar(root: Js, facts: Facts) -> Result<(), Js> {
    let id = "toolbar.bottom-legacy";
    let button = facts.view(id, "AppCompatImageButton", 0)?;
    let paint = facts.paint(id, "fill", "$surfaceContainer")?;
    let height = facts.size(id)?.need("height");
    append(
        root.need("when"),
        on!([LEGACY], { minHeight: height, paddingX: 0, background: "#00000000" }),
    );
    let leading = on!([LEGACY], { minWidth: button.need("width") });
    put(named(root, "leading")?, "when", js!([leading]));
    append(
        named(root, "items")?.need("when"),
        on!([LEGACY], { grow: 0 }),
    );
    let (cut, legacy) = (legacy_cut(), || js!([LEGACY]));
    let shadow = Shadow {
        reach: 2.5,
        down: 1.,
    };
    let parts = js!([
        bar_shadow(shadow, &cut, legacy()),
        ..bar_ground(paint, &[], &cut, "barCut", legacy()),
    ]);
    // The room goes before the actions that `bottom_parts` added.
    let actions = found(root.need("parts"), |one| is_named(one, "actions"));
    for one in entries(root.need("parts")) {
        if equal(one, actions) {
            append(parts, before_actions(legacy()))
        }
        append(parts, one)
    }
    append(parts, button_in_cut(&cut, legacy()));
    put(root, "parts", parts);
    Ok(())
}

/// The newer bar holds a floating button near its end, which has no shadow there.
fn embedded(root: Js, facts: Facts) -> Result<(), Js> {
    let id = "toolbar.bottom-button";
    let bar = facts.view(id, "BottomAppBar", 0)?;
    let page = facts.size(id)?;
    let button = facts.view(id, "FloatingActionButton", 0)?;
    let right = number(page, "width") - number(button, "x") - number(button, "width");
    append(
        root.need("parts"),
        js!({
            name: "floating-button",
            only: ["slot:floating-button", format!("!{LEGACY}")],
            style: { position: "absolute", top: number(button, "y") - number(bar, "y"), right: right },
            slot: "floating-button",
        }),
    );
    Ok(())
}

/// The app bar at the bottom of `material3` with its parts, and the two toolbars.
pub(super) fn toolbar(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("toolbar"), |_, root| {
        let (docked, floating) = ("toolbar.docked", "toolbar.floating");
        let (bar, items) = (facts.size(docked)?, facts.view(docked, "LinearLayout", 0)?);
        let inner = facts.view(floating, "LinearLayout", 0)?;
        let plain = facts.paint(docked, "fill", "$surfaceContainer")?;
        let vibrant = facts.paint("toolbar.docked-vibrant", "fill", "$primaryContainer")?;
        let when = js!([
            ..listed(root.need("when")),
            on!(["variant:docked|docked-vibrant"], {
                minHeight: bar.need("height"),
                paddingX: items.need("x"),
            }),
            on!(["variant:floating|floating-vibrant|floating-vertical|floating-vertical-vibrant"], {
                minHeight: facts.size(floating)?.need("height"),
                minWidth: facts.size("toolbar.floating-vertical")?.need("width"),
                width: "fit",
                padding: agrees(inner.need("x"), inner.need("y"), "the room in a floating toolbar")?,
                borderRadius: ROUND,
            }),
            on!(["variant:docked|floating|floating-vertical"], { background: plain }),
            on!(["variant:docked-vibrant|floating-vibrant|floating-vertical-vibrant"], {
                background: vibrant,
                color: "$onPrimaryContainer",
            }),
        ]);
        put(root, "when", when);
        bottom_parts(root, facts)?;
        append(
            change(named(root, "items")?, "when"),
            on!(["variant:floating-vertical|floating-vertical-vibrant"], { direction: "column" }),
        );
        legacy_bar(root, facts)?;
        embedded(root, facts)
    })
}

const PERMANENT: &str = "navigation-drawer.permanent";
/// The drawer of a page has corners at its open side; one that stays has none.
pub(super) fn drawer(from: Js, facts: Facts) -> Outcome {
    let id = "navigation-drawer";
    extended(from.need("base").need(id), |_, root| {
        let item = facts.view(id, "NavigationMenuItemView", 0)?;
        let style = root.need("style");
        let padding = style.need("padding");
        let start = facts.run(PERMANENT, "chosen", "$secondaryContainer")?;
        let style = js!({
            ..without(style, &["padding"]),
            paddingX: padding,
            paddingY: agrees(item.need("y"), start.need("start"), "the first place")?,
            elevation: facts.node(id, "NavigationView")?.need("elevation"),
        });
        put(root, "style", style);
        let stays = found(root.need("when"), |one| {
            when_has(one, "variant:permanent|standard")
        });
        let style = js!({
            background: facts.paint(PERMANENT, "fill", "$surfaceContainerLow")?,
            borderRadius: 0,
            elevation: 0,
        });
        put(stays, "style", style);
        Ok(())
    })
}

pub(super) fn drawer_item(from: Js, facts: Facts) -> Outcome {
    extended(
        from.need("base").need("navigation-drawer-item"),
        |_, root| {
            let id = "navigation-drawer";
            let row = facts.view(id, "NavigationMenuItemView", 0)?;
            put(root.need("style"), "height", row.need("height"));
            panes::chosen(root, facts, id)?;
            Ok(())
        },
    )
}

pub(super) fn bottom_sheet(from: Js, facts: Facts) -> Outcome {
    let id = "bottom-sheet";
    extended(from.need("base").need(id), |_, root| {
        let view = "BottomSheetDragHandleView";
        let (handle, grip) = (facts.view(id, view, 0)?, facts.image(id, view)?);
        let around = named(root, "handle")?;
        let style = js!({
            ..without(around.need("style"), &["paddingY"]),
            alignItems: "start",
            height: handle.need("height"),
            paddingTop: grip.need("y"),
        });
        put(around, "style", style);
        put(
            style_of(root, "grip")?,
            "background",
            text("$onSurfaceVariant"),
        );
        Ok(())
    })
}

/// Four corners, clockwise from the top left.
fn corners(radii: [Js; 4]) -> Js {
    let out = fresh();
    for (name, radius) in ["TopLeft", "TopRight", "BottomRight", "BottomLeft"]
        .iter()
        .zip(radii)
    {
        put(out, &format!("border{name}Radius"), radius)
    }
    out
}

/// A row is as high as its texts and 10dp around them. Rows apart from each other have small
/// corners where they face one another; a touched or chosen row has the large ones all around.
pub(super) fn list_row(from: Js, facts: Facts) -> Outcome {
    let id = "list-row";
    extended(from.need("base").need(id), |_, root| {
        let words = facts.view(id, "LinearLayout", 0)?;
        let small = facts.corner("list-row.segmented")?;
        let large = facts.corner("list-row.segmented-selected")?;
        restyled(
            root,
            js!({
                background: facts.paint(id, "fill", "#00000000")?,
                minHeight: 0,
                paddingX: words.need("x"),
                paddingY: words.need("y"),
                borderRadius: large,
            }),
        );
        let segmented = "variant:segmented";
        let when = js!([
            on!([segmented], {
                background: facts.paint("list-row.segmented", "fill", "$surface")?,
                ..corners([small; 4]),
            }),
            rule(
                js!([segmented, "first", "!last"]),
                corners([large, large, small, small])
            ),
            rule(
                js!([segmented, "last", "!first"]),
                corners([small, small, large, large])
            ),
        ]);
        for states in [
            &["first", "last"][..],
            &["selected"],
            &["pressed"],
            &["focused"],
            &["hovered"],
        ] {
            let conditions = js!([segmented]);
            for state in states {
                append(conditions, text(state))
            }
            append(when, rule(conditions, corners([large; 4])))
        }
        let faint = || on!(["disabled"], { color: "$onSurface/0.38" });
        let chosen = facts.paint("list-row-selected", "fill", "$secondaryContainer")?;
        let raised = facts.node("list-row-hovered", "ListItemCardView")?;
        let last = js!([
            on!(["selected"], { background: chosen }),
            faint(),
            // The card is a `MaterialShapeDrawable`, whose outline is opaque even where it is clear.
            on!(["hovered"], {
                elevation: raised.need("elevation"),
                elevationUnderBox: "band",
            }),
        ]);
        extend_array(when, last);
        put(root, "when", when);
        for name in ["hover", "press", "focus"] {
            put(style_of(root, name)?, "borderRadius", text("inherit"))
        }
        for name in ["overline", "supporting-text"] {
            append(change(named(root, name)?, "when"), faint())
        }
        Ok(())
    })
}
