//! Bars, tabs, menus and what stands over a page.
use super::*;
use toolbar_insets::{MARGIN, Start, with_insets};

/// Columns of one width, whatever they hold.
fn columns() -> Js {
    js!({
        display: "grid",
        gridAutoFlow: "column",
        gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] },
    })
}

/// The font of a chosen destination is bolder.
pub(super) fn chosen(root: Js, facts: Facts, id: &str) -> Outcome {
    let words = named(root, "label")?;
    let weight = facts.label(id, 0)?.need("font").need("weight");
    append(
        change(words, "when"),
        on!(["selected"], { fontWeight: weight }),
    );
    Ok(words)
}

pub(super) fn tab_bar(from: Js) -> Outcome {
    extended(from.need("base").need("tab-bar"), |_, root| {
        let style = js!({ ..without(root.need("style"), &["gap"]), ..columns() });
        put(root, "style", style);
        Ok(())
    })
}

pub(super) fn tab_bar_item(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("tab-bar-item"), |_, root| {
        let words = chosen(root, facts, "tab-bar")?;
        let line = facts.view("tab-bar", "MaterialTextView", 0)?;
        restyled(
            words,
            js!({ lineHeight: line.need("height"), fontExtentPadding: "none", ..own_view()? }),
        );
        Ok(())
    })
}

const RAIL: &str = "navigation-rail";
pub(super) fn rail(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need(RAIL), |_, root| {
        let menu = facts.view(RAIL, "NavigationRailMenuView", 0)?;
        put(root.need("style"), "paddingY", menu.need("y"));
        drop_member(style_of(root, "items")?, "gap");
        Ok(())
    })
}

pub(super) fn rail_item(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("navigation-rail-item"), |_, root| {
        let item = facts.view(RAIL, "NavigationRailItemView", 0)?;
        let mark = facts.view(RAIL, "View", 0)?;
        let top = number(mark, "y") - number(item, "y");
        restyled(root, js!({ height: item.need("height"), paddingTop: top }));
        restyled(chosen(root, facts, RAIL)?, own_view()?);
        Ok(())
    })
}

/// The strip draws its line at the bottom, below the mark of the chosen tab.
pub(super) fn tab_strip(from: Js) -> Outcome {
    extended(from.need("base").need("tab-strip"), |_, root| {
        let (tabs, line) = (named(root, "tabs")?, named(root, "divider")?);
        restyled(tabs, columns());
        restyled(
            line,
            js!({ position: "absolute", left: 0, right: 0, bottom: 0 }),
        );
        put(root, "parts", js!([line, tabs]));
        Ok(())
    })
}

pub(super) fn tab(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("tab"), |_, root| {
        let tall = "tab-strip-icons";
        let picture = facts.image(tall, "AppCompatImageView")?;
        let words = facts.frame(tall, 0)?;
        let with_icon = found(root.need("when"), |one| when_has(one, "slot:icon"));
        let height = facts.size(tall)?.need("height");
        put(with_icon.need("style"), "height", height);
        for name in ["label", "content"] {
            restyled(named(root, name)?, own_view()?)
        }
        let gap = number(words, "y") - number(picture, "y") - number(picture, "height");
        put(style_of(root, "stack")?, "gap", numeric(gap));
        let start = number(facts.run("tab-strip", "row", "$primary")?, "start");
        let side = start - number(facts.frame("tab-strip", 0)?, "x");
        for edge in ["left", "right"] {
            let side = agrees(2.5, side, "the start of the mark")?;
            put(style_of(root, "indicator")?, edge, side)
        }
        Ok(())
    })
}

pub(super) fn navigation_bar(from: Js, facts: Facts) -> Outcome {
    let id = "navigation-bar";
    let bar = extended(from.need("base").need(id), |_, root| {
        let title = named(root, "title")?;
        let start = number(facts.frame(id, 0)?, "x") - number(root.need("style"), "paddingX");
        let words = js!({
            ..title,
            name: "titles",
            style: { ..title.need("style"), direction: "column", paddingStart: start },
        });
        drop_member(words, "type");
        drop_member(words, "slot");
        let centered = found(words.need("when"), |one| when_has(one, "variant:centered"));
        let style = centered.need("style");
        put(style, "alignItems", text("center"));
        drop_member(style, "justifyContent");
        put(words, "only", js!(["slot:title|subtitle"]));
        let below = facts.ink("navigation-bar-subtitle", "$onSurface", 1)?;
        let parts = js!([
            { name: "title", type: "titleLarge", slot: "title" },
            {
                name: "subtitle",
                type: "titleMedium",
                style: { color: below },
                slot: "subtitle",
            },
        ]);
        put(words, "parts", parts);
        let parts = array();
        for one in entries(root.need("parts")) {
            append(parts, if equal(one, title) { words } else { one })
        }
        put(root, "parts", parts);
        menu_actions::with_own_view(root)?;
        // A menu goes up to the end of the bar.
        let menu = facts.view("navigation-bar-actions", "ActionMenuView", 0)?;
        let width = number(facts.size("navigation-bar-actions")?, "width");
        let end = width - number(menu, "x") - number(menu, "width");
        append(
            root.need("when"),
            on!(["slot:actions"], { paddingEnd: end }),
        );
        Ok(())
    })?;
    // `Widget.AppCompat.Toolbar.Button.Navigation` is 56dp wide.
    let button = 56.;
    let title = facts.frame("navigation-bar-leading", 0)?.need("x");
    agrees(button + MARGIN, title, "the title stands behind the button")?;
    let root = bar.need("root");
    let lead = number(style_of(root, "leading")?, "minWidth");
    let start = Start {
        lead: number(root.need("style"), "paddingX") + lead,
        button,
        navigation: numeric(0.),
    };
    with_insets(bar, start)
}

pub(super) fn menu_item(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("menu-item"), |_, root| {
        let side = facts.frame("menu-item", 0)?.need("x");
        put(root.need("style"), "paddingX", side);
        for name in ["label", "content"] {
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

pub(super) fn snack_bar(from: Js, facts: Facts) -> Outcome {
    extended(from.need("base").need("snack-bar"), |_, root| {
        let height = facts.size("snack-bar")?.need("height");
        put(root.need("style"), "minHeight", height);
        let acted = facts.size("snack-bar-action")?.need("height");
        append(
            root.need("when"),
            on!(["slot:action"], { minHeight: acted }),
        );
        Ok(())
    })
}

/// The text is at least 48dp high, and the buttons bring the room around them.
pub(super) fn alert_dialog(from: Js, facts: Facts) -> Outcome {
    let id = "alert-dialog";
    extended(from.need("base").need(id), |_, root| {
        let (size, title) = (facts.size(id)?, facts.frame(id, 0)?);
        let words = facts.view(id, "FrameLayout", 1)?;
        let button = facts.view(id, "MaterialButton", 1)?;
        let style = root.need("style");
        let side = agrees(
            style.need("padding"),
            title.need("x"),
            "the side of the dialog",
        )?;
        let below = number(size, "height") - number(button, "y") - number(button, "height");
        let style = js!({
            ..without(style, &["padding"]),
            paddingX: side,
            paddingTop: title.need("y"),
            paddingBottom: below,
        });
        put(root, "style", style);
        drop_member(style_of(root, "title")?, "paddingBottom");
        let height = words.need("height");
        put(named(root, "text")?, "style", js!({ minHeight: height }));
        let above = number(button, "y") - number(words, "y") - as_number(height);
        put(style_of(root, "actions")?, "paddingTop", numeric(above));
        Ok(())
    })
}

/// The digits themselves stand in the middle of the mark, not the line they are written on.
pub(super) fn badge(from: Js) -> Outcome {
    extended(from.need("base").need("badge"), |_, root| {
        for name in ["label", "content"] {
            restyled(
                named(root, name)?,
                js!({ fontExtentPadding: "none", lineHeight: 11, paddingTop: 1 }),
            )
        }
        Ok(())
    })
}

/// The framework draws it for `View.setTooltipText`, in the colors of the library's theme.
pub(super) fn tooltip(from: Js, facts: Facts) -> Outcome {
    extended(from.need("views").need("tooltip"), |_, root| {
        for name in ["text", "content"] {
            let words = named(root, name)?;
            let spacing = facts
                .label("tooltip", 0)?
                .need("font")
                .need("letterSpacing");
            let style = js!({ letterSpacing: fallback(spacing, || numeric(0.)) });
            assign(words, js!({ type: "bodySmall", style: style }))
        }
        facts.paint("tooltip", "fill", "$tooltip")?;
        Ok(())
    })
}
