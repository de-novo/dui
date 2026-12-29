//! What stands over a page: dialogs, menus, messages, cards, sheets and marks.
use super::*;

pub(super) fn card(facts: Facts) -> Outcome {
    Ok(js!({ root: {
        name: "container",
        style: {
            direction: "column",
            borderRadius: 4,
            background: "$card",
            color: "$onSurface",
            elevation: (facts.elevation("card")?),
            overflow: "hidden",
        },
        parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
    } }))
}

pub(super) fn divider(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("divider"), |_, root| {
        let line = facts.paint("divider", "fill", "$onSurface/0.12")?;
        put(root.need("style"), "background", line);
        Ok(())
    })
}

pub(super) fn badge(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("badge"), |_, root| {
        let size = facts.size("badge")?;
        let room = js!({ minWidth: (need(size, "width")), height: (need(size, "height")) });
        assign(root.need("style"), room);
        for name in ["label", "content"] {
            let words = named(root, name)?;
            put(words, "type", text("badge"));
            let style = js!({
                whiteSpace: "nowrap",
                fontExtentPadding: "none",
                lineHeight: 11,
                paddingTop: 0.5,
            });
            put(words, "style", style)
        }
        Ok(())
    })
}

pub(super) fn menu(facts: Facts) -> Outcome {
    Ok(js!({ root: {
        name: "container",
        style: {
            direction: "column",
            minWidth: 112,
            maxWidth: 280,
            paddingY: (need(facts.view("menu", "ListMenuItemView", 0)?, "y")),
            borderRadius: 4,
            background: "$menu",
            color: "$textPrimary",
            elevation: (facts.elevation("menu")?),
        },
        parts: [{ name: "items", style: { direction: "column" }, slot: "content" }],
    } }))
}

pub(super) fn menu_item(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("menu-item"), |_, root| {
        let style = js!({
            minHeight: (need(facts.size("menu-item")?, "height")),
            paddingX: (need(facts.frame("menu-item", 0)?, "x")),
            color: (facts.ink("menu-item", "$textPrimary", 0)?),
        });
        assign(root.need("style"), style);
        let disabled = facts.ink("menu-item-disabled", "$textDisabled", 0)?;
        put(
            root,
            "when",
            js!([(on!(["disabled"], { color: disabled }))]),
        );
        for name in ["label", "content", "shortcut"] {
            put(named(root, name)?, "type", text("bodyLarge"))
        }
        for (name, color) in [
            ("hover", "$rowHovered"),
            ("press", "$rowPressed"),
            ("focus", "$rowFocused"),
        ] {
            put(style_of(root, name)?, "background", text(color))
        }
        Ok(())
    })
}

pub(super) fn snack_bar(facts: Facts) -> Outcome {
    let size = facts.size("snack-bar")?;
    let led = facts.size("snack-bar-action")?;
    let x = need(facts.frame("snack-bar", 0)?, "x");
    let words = js!({ grow: 1, shrink: 1, minWidth: 0, paddingY: 14 });
    let style = js!({
        alignItems: "center",
        minHeight: (need(size, "height")),
        minWidth: (need(size, "width")),
        paddingX: x,
        borderRadius: 4,
        background: "$snackBar",
        color: "$onSnackBar/0.87",
        elevation: (facts.elevation("snack-bar")?),
    });
    let action = js!({
        color: (facts.ink("snack-bar-action", "$snackBarAction", 1)?),
        paddingStart: 16,
    });
    Ok(js!({ root: {
        name: "container",
        style: style,
        when: [(on!(["slot:action"], { minHeight: (need(led, "height")) }))],
        parts: [
            { name: "text", type: "bodyMedium", slot: "text", style: words },
            { name: "content", type: "bodyMedium", slot: "content", style: words },
            (label("action", "labelLarge", action)?),
        ],
    } }))
}

/// The title is no larger than the text of a list, and the buttons are as high as their views.
pub(super) fn alert_dialog(facts: Facts) -> Outcome {
    let id = "alert-dialog";
    let size = facts.size(id)?;
    let title = facts.frame(id, 0)?;
    let words = facts.view(id, "FrameLayout", 1)?;
    let button = facts.view(id, "MaterialButton", 1)?;
    let cancel = facts.view(id, "MaterialButton", 0)?;
    let side = js!({ paddingX: (need(title, "x")) });
    let (y, height) = (number(button, "y"), number(button, "height"));
    let (x, width) = (number(button, "x"), number(button, "width"));
    let style = js!({
        direction: "column",
        minWidth: 280,
        maxWidth: 560,
        paddingTop: (need(title, "y")),
        paddingBottom: (number(size, "height") - y - height),
        borderRadius: 4,
        background: "$dialog",
        elevation: (facts.elevation(id)?),
    });
    let title_style = js!({ color: (facts.ink(id, "$dialogTitle", 0)?) });
    let text_style = js!({
        minHeight: (need(words, "height")),
        color: (facts.ink(id, "$onSurface/0.6", 1)?),
    });
    let actions = js!({
        justifyContent: "end",
        gap: (x - number(cancel, "x") - number(cancel, "width")),
        paddingTop: (y - number(words, "y") - number(words, "height")),
        paddingEnd: (number(size, "width") - x - width),
    });
    Ok(js!({ root: {
        name: "container",
        style: style,
        parts: [
            { name: "icon", slot: "icon", style: { square: 24, marginStart: (need(title, "x")) } },
            { name: "title", type: "bodyLarge", slot: "title", style: (spread(side, title_style)) },
            { name: "text", type: "bodyMedium", slot: "text", style: (spread(side, text_style)) },
            {
                name: "content",
                type: "bodyMedium",
                slot: "content",
                style: (spread(side, js!({ direction: "column" }))),
            },
            { name: "actions", slot: "actions", style: actions },
        ],
    } }))
}

/// It has no handle, and corners only where the app gives it some.
pub(super) fn bottom_sheet(facts: Facts) -> Outcome {
    let id = "bottom-sheet.plain";
    Ok(js!({ root: {
        name: "container",
        style: {
            direction: "column",
            width: "fill",
            maxWidth: 640,
            background: (facts.paint(id, "fill", "$sheet")?),
            elevation: (need(facts.node(id, "FrameLayout")?, "elevation")),
        },
        parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
    } }))
}

/// The framework draws it, in the colors of the theme.
pub(super) fn tooltip(from: Js, facts: Facts) -> Outcome {
    extended(from.need("views").need("tooltip"), |_, root| {
        for name in ["text", "content"] {
            let words = named(root, name)?;
            let font = need(facts.label("tooltip", 0)?, "font");
            let spacing = fallback(need(font, "letterSpacing"), || numeric(0.));
            put(words, "type", text("bodySmall"));
            put(words, "style", js!({ letterSpacing: spacing }))
        }
        let ink = facts.ink("tooltip", "$onTooltip", 0)?;
        put(root.need("style"), "color", ink);
        facts.paint("tooltip", "fill", "$tooltip")?;
        Ok(())
    })
}
